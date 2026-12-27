//! The corner panel: on or off, the switches and the volume. It is a small menu, so
//! everything else is in the icon's right-click menu. Before that, it asks for the license
//! key.

use crate::theme::{Colors, EDGE, SMALL, TEXT, medium, regular};
use crate::widgets::{Look, colors, field, key, mascot, paragraph, row, slider, switch_row, text};
use eframe::egui::{
    Align2, Color32, Event, Frame, Key, Margin, MouseWheelUnit, Rect, Ui, ViewportCommand, pos2,
    vec2,
};
use klybbi_link::{Group, State, SwitchInfo, ToEngine};

/// How much one step of the mouse wheel changes the volume.
const WHEEL_STEP: f32 = 4.0;

const HEADER: f32 = 32.0;
const SWITCH: f32 = 36.0;
const VOLUME: f32 = 32.0;
/// Around the line between the switches and the volume.
const GAP: f32 = 6.0;

/// Where text starts inside a row.
const INSIDE: f32 = 8.0;

const WELCOME: &str = "Klybbi lives beside the clock. If you can't see its icon, click ^ there \
                       and drag it out.\n\nIt hears keys only to play sounds. It never saves or \
                       sends what you type.";

const LOCKED: &str = "Paste your license key to turn on the sounds.";
const NO_KEY: &str = "No key yet? Test the sound, then get one on the Klybbi website.";
const WRONG_KEY: &str = "This key doesn't work. Copy all of it, starting with KLYBBI.";

const UPDATING: &str = "Klybbi starts again by itself.";
const UPDATE_FAILED: &str = "That didn't work. Check your internet and try again.";

/// Where an update is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    No,
    /// The user clicked the button.
    Asked,
    /// How much is downloaded, from 0 to 100.
    Downloading(u8),
    Failed,
}

pub struct Panel {
    pub state: State,
    pub update: Update,
    /// What is in the field for the license key.
    license: String,
    /// Part of a wheel step that wasn't enough to change the volume.
    wheel: f32,
    /// What the user changed, for the engine.
    pub changes: Vec<ToEngine>,
}

impl Panel {
    pub fn new(state: State) -> Self {
        Self {
            state,
            update: Update::No,
            license: String::new(),
            wheel: 0.0,
            changes: Vec::new(),
        }
    }

    /// Draws the panel and returns the height it needs.
    pub fn ui(&mut self, ui: &mut Ui) -> f32 {
        let frame = Frame::NONE.inner_margin(Margin::same(EDGE as i8));
        let shown = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            self.header(ui);
            ui.add_space(GAP);
            if !self.state.licensed {
                self.ask_for_license(ui);
                self.offer_update(ui);
                return;
            }
            if self.state.first_time {
                self.welcome(ui);
                line(ui);
            }
            for switch in self.state.switches.clone() {
                self.switch(ui, &switch);
            }
            line(ui);
            self.volume(ui);
            self.offer_update(ui);
        });
        shown.response.rect.height()
    }

    fn sounding(&self) -> bool {
        self.state.on && !self.state.muted_for_now
    }

    /// Color means sound, so it is gray while Klybbi is quiet.
    fn color(&self, colors: &Colors) -> Color32 {
        let mut switches = self.state.switches.iter();
        match switches.find(|switch| switch.id == self.state.switch) {
            Some(switch) if self.sounding() => colors.group(switch.group),
            _ => colors.quiet,
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, HEADER);
        // In line with the drawn switches and their names.
        let middle = pos2(place.left() + 19.0, place.center().y);
        let blob = Rect::from_center_size(middle, vec2(24.0, 19.0));
        mascot(ui, blob, self.state.licensed && !self.sounding());
        let name = place.with_min_x(place.left() + 38.0);
        text(
            ui,
            name,
            Align2::LEFT_CENTER,
            "Klybbi",
            medium(TEXT),
            colors.text,
        );
        if !self.state.licensed {
            return;
        }

        let place = Rect::from_center_size(
            pos2(place.right() - 26.0, place.center().y),
            vec2(52.0, 26.0),
        );
        let word = match (self.state.on, self.state.muted_for_now) {
            (true, false) => "On",
            (true, true) => "Muted",
            (false, _) => "Off",
        };
        let look = Look::Toggle(self.sounding(), self.color(colors));
        if key(ui, place, "Klybbi sounds", word, &look).clicked() {
            self.state.on = !self.sounding();
            self.state.muted_for_now = false;
            self.changes.push(ToEngine::SetOn(self.state.on));
        }
    }

    fn ask_for_license(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        paragraph(ui, INSIDE, LOCKED, colors.text);
        ui.add_space(10.0);
        let place = row(ui, 30.0).shrink2(vec2(INSIDE, 0.0));
        let typed = field(ui, place, "License key", "KLYBBI-", &mut self.license);
        if typed.changed() {
            self.state.wrong_key = false;
        }
        let mut done = typed.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

        ui.add_space(8.0);
        // After a wrong key, the next thing to do is to paste another one.
        let paste = self.license.trim().is_empty() || self.state.wrong_key;
        let word = if paste { "Paste key" } else { "Unlock" };
        let place = row(ui, 30.0).shrink2(vec2(INSIDE, 0.0));
        let (left, right) = place.split_left_right_at_fraction(0.5);
        let (left, right) = (
            left.with_max_x(left.right() - 4.0),
            right.with_min_x(right.left() + 4.0),
        );
        if key(ui, right, "Test sound", "Test sound", &Look::Plain).clicked() {
            self.changes.push(ToEngine::TestSound);
        }
        if key(ui, left, word, word, &Look::Plain).clicked() {
            if paste {
                // Comes back as `Event::Paste`.
                ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
            } else {
                done = true;
            }
        }
        // A key is always pasted whole, so it can be checked at once.
        let pasted = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                Event::Paste(text) => Some(text.split_whitespace().collect()),
                _ => None,
            })
        });
        if let Some(pasted) = pasted {
            self.license = pasted;
            done = true;
        }
        if done && !self.license.trim().is_empty() {
            self.changes.push(ToEngine::Unlock(self.license.clone()));
        }

        ui.add_space(10.0);
        let (words, color) = if self.state.wrong_key {
            (WRONG_KEY, colors.text)
        } else {
            (NO_KEY, colors.quiet)
        };
        paragraph(ui, INSIDE, words, color);
        ui.add_space(6.0);
    }

    fn welcome(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        paragraph(ui, INSIDE, WELCOME, colors.text);
        ui.add_space(10.0);
        let place = row(ui, 30.0).shrink2(vec2(INSIDE, 0.0));
        if key(ui, place, "Got it", "Got it", &Look::Plain).clicked() {
            self.state.first_time = false;
            self.changes.push(ToEngine::Understood);
        }
        ui.add_space(4.0);
    }

    fn offer_update(&mut self, ui: &mut Ui) {
        let Some(version) = self.state.newer else {
            return;
        };
        line(ui);
        let colors = colors(ui);
        if let Update::Asked | Update::Downloading(_) = self.update {
            let words = match self.update {
                Update::Downloading(percent @ 1..) => format!("Updating\u{2026} {percent}%"),
                _ => "Updating\u{2026}".into(),
            };
            paragraph(ui, INSIDE, &words, colors.text);
            paragraph(ui, INSIDE, UPDATING, colors.quiet);
        } else {
            if self.update == Update::Failed {
                paragraph(ui, INSIDE, UPDATE_FAILED, colors.text);
                ui.add_space(8.0);
            }
            let word = format!("Update to {version}");
            let place = row(ui, 30.0).shrink2(vec2(INSIDE, 0.0));
            if key(ui, place, &word, &word, &Look::Plain).clicked() {
                self.update = Update::Asked;
            }
        }
        ui.add_space(4.0);
    }

    fn switch(&mut self, ui: &mut Ui, switch: &SwitchInfo) {
        let chosen = switch.id == self.state.switch;
        let color = self.color(colors(ui));
        let place = row(ui, SWITCH);
        if switch_row(ui, place, &switch.name, group(switch.group), chosen, color).clicked() {
            self.state.switch.clone_from(&switch.id);
            self.changes.push(ToEngine::Pick(switch.id.clone()));
        }
    }

    fn volume(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, VOLUME).shrink2(vec2(INSIDE, 0.0));
        text(
            ui,
            place,
            Align2::LEFT_CENTER,
            "Volume",
            regular(SMALL),
            colors.quiet,
        );
        let before = self.state.volume;
        let rail = place.with_min_x(place.left() + 58.0);
        slider(ui, rail, "Volume", &mut self.state.volume);
        self.volume_by_wheel(ui);
        if self.state.volume != before {
            self.changes.push(ToEngine::SetVolume(self.state.volume));
        }
    }

    /// The wheel changes the volume anywhere on the panel.
    fn volume_by_wheel(&mut self, ui: &Ui) {
        let turned: f32 = ui.input(|input| {
            let events = input.events.iter();
            let turned = events.filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => Some(match unit {
                    MouseWheelUnit::Line => delta.y,
                    MouseWheelUnit::Point => delta.y / 50.0,
                    MouseWheelUnit::Page => delta.y * 5.0,
                }),
                _ => None,
            });
            turned.sum()
        });
        self.wheel += turned * WHEEL_STEP;
        let steps = self.wheel.trunc();
        self.wheel -= steps;
        let volume = f32::from(self.state.volume) + steps;
        self.state.volume = volume.clamp(0.0, 100.0) as u8;
    }
}

fn group(group: Group) -> &'static str {
    match group {
        Group::Creamy => "Creamy",
        Group::Thocky => "Thocky",
        Group::Clacky => "Clacky",
        Group::Clicky => "Clicky",
        Group::Quiet => "Quiet",
    }
}

fn line(ui: &mut Ui) {
    ui.add_space(GAP);
    let place = row(ui, 1.0).shrink2(vec2(INSIDE, 0.0));
    ui.painter().rect_filled(place, 0.0, colors(ui).line);
    ui.add_space(GAP);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use eframe::egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, NodeT, Queryable};

    fn state() -> State {
        let switch = |id: &str, name: &str, group| SwitchInfo {
            id: id.into(),
            name: name.into(),
            group,
        };
        State {
            licensed: true,
            wrong_key: false,
            on: true,
            muted_for_now: false,
            volume: 80,
            switch: "custard".into(),
            switches: vec![
                switch("bamboo", "Bamboo", Group::Thocky),
                switch("custard", "Custard", Group::Creamy),
                switch("pepper", "Pepper", Group::Clacky),
                switch("thunder", "Thunder", Group::Clicky),
            ],
            first_time: false,
            newer: None,
        }
    }

    fn open(state: State) -> Harness<'static, Panel> {
        let harness = Harness::builder().with_size(vec2(theme::WIDTH, 500.0));
        let mut ready = false;
        let mut harness = harness.build_ui_state(
            move |ui, panel: &mut Panel| {
                // The fonts are ready one frame later.
                if std::mem::replace(&mut ready, true) {
                    panel.ui(ui);
                } else {
                    theme::install(ui.ctx());
                }
            },
            Panel::new(state),
        );
        harness.run();
        harness
    }

    fn click(harness: &mut Harness<'_, Panel>, button: &str) {
        harness.get_by_role_and_label(Role::Button, button).click();
        harness.run();
    }

    fn changes(harness: &mut Harness<'_, Panel>) -> Vec<ToEngine> {
        std::mem::take(&mut harness.state_mut().changes)
    }

    #[test]
    fn every_switch_can_be_picked() {
        let mut panel = open(state());
        for (id, name) in [
            ("pepper", "Pepper"),
            ("bamboo", "Bamboo"),
            ("thunder", "Thunder"),
            ("custard", "Custard"),
        ] {
            click(&mut panel, name);
            assert_eq!(changes(&mut panel), [ToEngine::Pick(id.into())]);
            assert_eq!(panel.state().state.switch, id);
        }
    }

    #[test]
    fn it_can_be_turned_off_and_on() {
        let mut panel = open(state());
        for on in [false, true] {
            click(&mut panel, "Klybbi sounds");
            assert_eq!(changes(&mut panel), [ToEngine::SetOn(on)]);
        }
    }

    #[test]
    fn sound_comes_back_from_mute_for_an_hour() {
        let mut panel = open(State {
            muted_for_now: true,
            ..state()
        });
        click(&mut panel, "Klybbi sounds");
        assert_eq!(changes(&mut panel), [ToEngine::SetOn(true)]);
        assert!(panel.state().sounding());
    }

    fn locked() -> State {
        State {
            licensed: false,
            first_time: true,
            ..state()
        }
    }

    #[test]
    fn without_a_license_there_is_only_a_place_for_the_key() {
        let mut panel = open(locked());
        for hidden in ["Klybbi sounds", "Custard", "Volume", WELCOME] {
            assert!(panel.query_by_label(hidden).is_none(), "{hidden}");
        }
        // The answer of the engine.
        panel.state_mut().state = State {
            first_time: true,
            ..state()
        };
        panel.run();
        assert!(panel.query_by_label(LOCKED).is_none());
        assert!(panel.query_by_label(WELCOME).is_some());
    }

    #[test]
    fn a_pasted_key_is_sent_at_once() {
        let mut panel = open(locked());
        click(&mut panel, "Paste key");
        assert_eq!(changes(&mut panel), []);
        panel.event(Event::Paste(" KLYBBI-12\r\n34 ".into()));
        panel.run();
        let sent = [ToEngine::Unlock("KLYBBI-1234".into())];
        assert_eq!(changes(&mut panel), sent);

        panel.state_mut().state.wrong_key = true;
        panel.run();
        assert!(panel.query_by_label(WRONG_KEY).is_some());
        click(&mut panel, "Paste key");
        assert_eq!(changes(&mut panel), []);
        panel.event(Event::Paste("KLYBBI-56".into()));
        panel.run();
        assert_eq!(changes(&mut panel), [ToEngine::Unlock("KLYBBI-56".into())]);
    }

    #[test]
    fn the_sound_can_be_tested_without_a_key() {
        let mut panel = open(locked());
        click(&mut panel, "Test sound");
        assert_eq!(changes(&mut panel), [ToEngine::TestSound]);
    }

    #[test]
    fn a_key_can_be_typed() {
        let mut panel = open(locked());
        panel.key_press(Key::Tab);
        panel.run();
        panel.event(Event::Text("KLYBBI-7".into()));
        panel.run();
        assert_eq!(changes(&mut panel), []);
        assert!(panel.query_by_label("Unlock").is_some());
        panel.key_press(Key::Enter);
        panel.run();
        assert_eq!(changes(&mut panel), [ToEngine::Unlock("KLYBBI-7".into())]);
    }

    #[test]
    fn new_users_see_where_the_icon_is_until_they_click() {
        let mut panel = open(State {
            first_time: true,
            ..state()
        });
        assert!(panel.query_by_label(WELCOME).is_some());
        click(&mut panel, "Got it");
        assert_eq!(changes(&mut panel), [ToEngine::Understood]);
        assert!(panel.query_by_label(WELCOME).is_none());
    }

    #[test]
    fn an_update_starts_only_after_a_click_and_can_be_tried_again() {
        let mut panel = open(state());
        assert!(panel.query_by_label("Update to 9.1.0").is_none());
        for licensed in [true, false] {
            let mut panel = open(State {
                licensed,
                newer: Some("9.1.0".parse().unwrap()),
                ..state()
            });
            assert_eq!(panel.state().update, Update::No);
            click(&mut panel, "Update to 9.1.0");
            assert_eq!(panel.state().update, Update::Asked);

            panel.state_mut().update = Update::Downloading(40);
            panel.run();
            assert!(panel.query_by_label("Updating\u{2026} 40%").is_some());
            assert!(panel.query_by_label("Update to 9.1.0").is_none());

            panel.state_mut().update = Update::Failed;
            panel.run();
            assert!(panel.query_by_label(UPDATE_FAILED).is_some());
            click(&mut panel, "Update to 9.1.0");
            assert_eq!(panel.state().update, Update::Asked);
        }
        assert_eq!(changes(&mut panel), []);
    }

    #[test]
    fn the_volume_works_with_the_wheel_and_stays_in_range() {
        let mut panel = open(state());
        let mut turn = |lines: f32| {
            panel.event(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0.0, lines),
                phase: eframe::egui::TouchPhase::Move,
                modifiers: eframe::egui::Modifiers::NONE,
            });
            // egui animates turning for a while, so `run` would wait too long.
            panel.run_steps(3);
            changes(&mut panel)
        };
        assert_eq!(turn(1.0), [ToEngine::SetVolume(84)]);
        assert_eq!(turn(100.0), [ToEngine::SetVolume(100)]);
        assert_eq!(turn(1.0), []);
        assert_eq!(turn(-100.0), [ToEngine::SetVolume(0)]);
    }

    #[test]
    fn the_volume_slider_works_with_the_mouse_and_the_arrow_keys() {
        let mut panel = open(state());
        let slider = panel.get_by_role_and_label(Role::Slider, "Volume");
        let place = slider.rect();
        slider.click();
        panel.run();
        // A click in the middle.
        assert_eq!(changes(&mut panel), [ToEngine::SetVolume(50)]);

        panel.drag_at(place.center());
        panel.run();
        panel.hover_at(place.right_center());
        panel.run();
        panel.drop_at(place.right_center());
        panel.run();
        assert_eq!(changes(&mut panel).last(), Some(&ToEngine::SetVolume(100)));

        let slider = panel.get_by_role_and_label(Role::Slider, "Volume");
        slider.focus();
        panel.run();
        panel.key_press(Key::ArrowLeft);
        panel.run();
        assert_eq!(changes(&mut panel), [ToEngine::SetVolume(99)]);
    }

    #[test]
    fn everything_works_with_only_the_keyboard() {
        let mut panel = open(state());
        let mut seen = Vec::new();
        for _ in 0..6 {
            panel.key_press(Key::Tab);
            panel.run();
            let focused = panel.query_all(By::new().predicate(|node| node.is_focused()));
            seen.extend(focused.filter_map(|node| node.accesskit_node().label()));
        }
        let all = [
            "Klybbi sounds",
            "Bamboo",
            "Custard",
            "Pepper",
            "Thunder",
            "Volume",
        ];
        assert_eq!(seen, all);

        panel.key_press(Key::Tab);
        panel.run();
        panel.key_press(Key::Tab);
        panel.run();
        panel.key_press(Key::Enter);
        panel.run();
        assert_eq!(changes(&mut panel), [ToEngine::Pick("bamboo".into())]);
    }
}
