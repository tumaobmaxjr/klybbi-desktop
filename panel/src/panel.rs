//! The corner panel: on or off, the switches and the volume. It is a small menu, so
//! everything else is behind the three dots, and in the icon's right-click menu.

use crate::theme::{Colors, EDGE, SMALL, TEXT, medium, regular};
use crate::widgets::{
    Look, back, colors, dots, key, mascot, paragraph, row, setting, slider, switch_row, text,
};
use eframe::egui::style::{ScrollFadeStyle, ScrollStyle};
use eframe::egui::{
    Align2, Color32, Event, Frame, Margin, MouseWheelUnit, Rect, ScrollArea, Ui, UiBuilder, pos2,
    vec2,
};
use klybbi_link::{Group, State, SwitchInfo, ToEngine, Version};

/// How much one step of the mouse wheel changes the volume.
const WHEEL_STEP: f32 = 4.0;

const HEADER: f32 = 32.0;
const SWITCH: f32 = 36.0;
const VOLUME: f32 = 32.0;
/// The name of a group above its switches.
const HEADING: f32 = 24.0;
/// The most room that the list of switches gets, so the panel stays small. It ends in the
/// middle of a switch, which shows that there are more.
const LIST: f32 = 234.0;
/// Around the line between the switches and the volume.
const GAP: f32 = 6.0;

/// Where text starts inside a row.
const INSIDE: f32 = 8.0;

const WELCOME: &str = "Klybbi lives beside the clock. If you can't see its icon, click ^ there \
                       and drag it out.\n\nIt hears keys only to play sounds. It never saves or \
                       sends what you type.";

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
    /// The settings are open.
    settings: bool,
    /// The settings are as high as the rest, so the window doesn't jump.
    height: f32,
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
            settings: false,
            height: 0.0,
            wheel: 0.0,
            changes: Vec::new(),
        }
    }

    /// Draws the panel and returns the height it needs.
    pub fn ui(&mut self, ui: &mut Ui) -> f32 {
        let frame = Frame::NONE.inner_margin(Margin::same(EDGE as i8));
        let shown = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            if self.settings {
                self.settings(ui);
                return;
            }
            self.header(ui);
            ui.add_space(GAP);
            if self.state.first_time {
                self.welcome(ui);
                line(ui);
            }
            self.list(ui);
            thin_line(ui);
            ui.add_space(GAP);
            self.volume(ui);
            self.offer_update(ui);
        });
        self.height = shown.response.rect.height();
        self.height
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
        mascot(ui, blob, !self.sounding());
        let name = place.with_min_x(place.left() + 38.0);
        text(
            ui,
            name,
            Align2::LEFT_CENTER,
            "Klybbi",
            medium(TEXT),
            colors.text,
        );
        let more = Rect::from_center_size(
            pos2(place.right() - 72.0, place.center().y),
            vec2(32.0, 28.0),
        );
        if dots(ui, more, "Settings").clicked() {
            self.settings = true;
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

    /// Everything that is not needed every day.
    fn settings(&mut self, ui: &mut Ui) {
        let top = ui.cursor().top();
        let place = row(ui, HEADER);
        if back(ui, place, "Settings").clicked() {
            self.settings = false;
        }
        ui.add_space(GAP);

        let state = &mut self.state;
        for (name, on, change) in [
            (
                "Release sounds",
                &mut state.release_sounds,
                ToEngine::SetReleaseSounds as fn(bool) -> ToEngine,
            ),
            (
                "Start with Windows",
                &mut state.start_with_windows,
                ToEngine::SetStartWithWindows,
            ),
            (
                "Look for updates",
                &mut state.look_for_updates,
                ToEngine::SetLookForUpdates,
            ),
        ] {
            if setting(ui, SWITCH, name, Some(*on)).clicked() {
                *on = !*on;
                self.changes.push(change(*on));
            }
        }
        line(ui);
        if self.sounding() && setting(ui, SWITCH, "Mute for 1 hour", None).clicked() {
            self.changes.push(ToEngine::MuteForAnHour);
            self.settings = false;
        }
        if setting(ui, SWITCH, "Exit Klybbi", None).clicked() {
            self.changes.push(ToEngine::Exit);
        }

        let bottom = top + self.height - 2.0 * EDGE;
        ui.add_space((bottom - ui.cursor().top() - HEADING).max(0.0));
        let place = row(ui, HEADING);
        text(
            ui,
            place.with_min_x(place.left() + 10.0),
            Align2::LEFT_CENTER,
            &format!("Version {}", Version::this()),
            regular(SMALL),
            colors(ui).quiet,
        );
    }

    /// The switches, by how they sound. It scrolls when there are many.
    fn list(&mut self, ui: &mut Ui) {
        let mut switches = self.state.switches.clone();
        switches.sort_by(|a, b| (a.group, &a.name).cmp(&(b.group, &b.name)));
        let starts_group =
            |index: usize| index == 0 || switches[index].group != switches[index - 1].group;

        let mut whole = 0.0;
        let mut chosen = 0.0;
        for (index, switch) in switches.iter().enumerate() {
            whole += if starts_group(index) { HEADING } else { 0.0 };
            if switch.id == self.state.switch {
                chosen = whole;
            }
            whole += SWITCH;
        }
        // Between the last switch and the line below. A switch that is cut off touches it.
        whole += GAP;

        let place = row(ui, LIST.min(whole));
        // The scroll bar is in the empty edge of the panel.
        let with_bar = place.with_max_x(place.right() + EDGE - 1.0);
        let list = ui.scope_builder(UiBuilder::new().max_rect(with_bar), |ui| {
            ui.visuals_mut().clip_rect_margin = 0.0;
            ui.spacing_mut().scroll = SCROLL;
            let mut area = ScrollArea::vertical().auto_shrink(false);
            let opened = ui.id().with("opened");
            if !ui.data_mut(|data| std::mem::replace(data.get_temp_mut_or(opened, false), true))
                && chosen + SWITCH > place.height()
            {
                let above = (place.height() - SWITCH) / 2.0;
                let most = whole - place.height();
                area = area.vertical_scroll_offset((chosen - above).clamp(0.0, most));
            }
            area.show(ui, |ui| {
                ui.set_max_width(place.width());
                for (index, switch) in switches.iter().enumerate() {
                    if starts_group(index) {
                        heading(ui, group(switch.group));
                    }
                    self.switch(ui, switch);
                }
                ui.add_space(GAP);
            })
        });
        if list.inner.state.offset.y > 0.5 {
            let line = place.with_max_y(place.top() + 1.0);
            let line = line.shrink2(vec2(INSIDE, 0.0));
            ui.painter().rect_filled(line, 0.0, colors(ui).line);
        }
    }

    fn switch(&mut self, ui: &mut Ui, switch: &SwitchInfo) {
        let chosen = switch.id == self.state.switch;
        let color = self.color(colors(ui));
        let place = row(ui, SWITCH);
        let shown = switch_row(ui, place, &switch.name, &switch.real, chosen, color);
        if shown.gained_focus() {
            ui.scroll_to_rect(place, None);
        }
        if shown.clicked() {
            self.state.switch.clone_from(&switch.id);
            self.changes.push(ToEngine::Pick(switch.id.clone()));
        }
    }

    fn volume(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, VOLUME);
        let here = ui.rect_contains_pointer(place);
        let place = place.shrink2(vec2(INSIDE, 0.0));
        let before = self.state.volume;
        let rail = place.with_min_x(place.left() + 58.0);
        let slider = slider(ui, rail, "Volume", &mut self.state.volume);
        if here {
            self.volume_by_wheel(ui);
        }
        // How loud it is only matters while changing it.
        let words = if here || slider.dragged() || slider.has_focus() {
            format!("{}%", self.state.volume)
        } else {
            "Volume".into()
        };
        text(
            ui,
            place,
            Align2::LEFT_CENTER,
            &words,
            regular(SMALL),
            colors.quiet,
        );
        if self.state.volume != before {
            self.changes.push(ToEngine::SetVolume(self.state.volume));
        }
    }

    /// The wheel changes the volume over the slider. Over the list, it scrolls.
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

/// Thin, and wider under the pointer. It never covers a switch.
const SCROLL: ScrollStyle = ScrollStyle {
    floating: true,
    content_margin: Margin::ZERO,
    bar_width: 5.0,
    handle_min_length: 24.0,
    bar_inner_margin: 0.0,
    bar_outer_margin: 0.0,
    floating_width: 3.0,
    floating_allocated_width: 0.0,
    foreground_color: true,
    dormant_background_opacity: 0.0,
    active_background_opacity: 0.0,
    interact_background_opacity: 0.0,
    dormant_handle_opacity: 0.3,
    active_handle_opacity: 0.5,
    interact_handle_opacity: 0.8,
    fade: ScrollFadeStyle {
        strength: 0.0,
        size: 0.0,
    },
};

fn heading(ui: &mut Ui, words: &str) {
    let place = row(ui, HEADING);
    text(
        ui,
        place.with_min_x(place.left() + 10.0),
        Align2::LEFT_CENTER,
        words,
        regular(SMALL),
        colors(ui).quiet,
    );
}

fn line(ui: &mut Ui) {
    ui.add_space(GAP);
    thin_line(ui);
    ui.add_space(GAP);
}

fn thin_line(ui: &mut Ui) {
    let place = row(ui, 1.0).shrink2(vec2(INSIDE, 0.0));
    ui.painter().rect_filled(place, 0.0, colors(ui).line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use eframe::egui::Key;
    use eframe::egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{By, NodeT, Queryable};

    fn state() -> State {
        let switch = |id: &str, name: &str, group| SwitchInfo {
            id: id.into(),
            name: name.into(),
            real: String::new(),
            group,
        };
        State {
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
            release_sounds: true,
            start_with_windows: false,
            look_for_updates: true,
        }
    }

    /// As many as in the plan, and the last one is chosen.
    fn many() -> State {
        let groups = [
            Group::Quiet,
            Group::Creamy,
            Group::Thocky,
            Group::Clacky,
            Group::Clicky,
        ];
        let switches = (0..24).map(|number| SwitchInfo {
            id: number.to_string(),
            name: format!("Switch {number:02}"),
            real: "Topre Purple Hybrid".into(),
            group: groups[number % 5],
        });
        State {
            switches: switches.collect(),
            switch: "20".into(),
            ..state()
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
    fn many_switches_do_not_make_it_longer() {
        let mut eight = many();
        eight.switches.truncate(8);
        let height = |state| open(state).state().height;
        assert_eq!(height(many()), height(eight));
        assert!(height(many()) < 340.0, "{}", height(many()));
        assert!(height(state()) < height(many()) + 0.1);
    }

    #[test]
    fn it_opens_at_the_chosen_switch_and_the_list_scrolls() {
        let mut panel = open(many());
        let line = panel.get_by_role_and_label(Role::Slider, "Volume").rect();
        let shown = |panel: &Harness<'_, Panel>, name: &str| {
            let place = panel.get_by_role_and_label(Role::Button, name).rect();
            place.top() > HEADER && place.bottom() < line.top()
        };
        // It is the last one, because its group is Quiet.
        assert!(shown(&panel, "Switch 20") && !shown(&panel, "Switch 01"));

        let middle = panel
            .get_by_role_and_label(Role::Button, "Switch 20")
            .rect();
        turn(&mut panel, middle, 100.0);
        assert!(shown(&panel, "Switch 01") && !shown(&panel, "Switch 20"));
        assert_eq!(changes(&mut panel), []);
        click(&mut panel, "Switch 01");
        assert_eq!(changes(&mut panel), [ToEngine::Pick("1".into())]);
    }

    #[test]
    fn the_keyboard_scrolls_the_list() {
        let mut panel = open(State {
            switch: "1".into(),
            ..many()
        });
        panel
            .get_by_role_and_label(Role::Button, "Switch 20")
            .focus();
        panel.run_steps(60);
        let place = panel
            .get_by_role_and_label(Role::Button, "Switch 20")
            .rect();
        let slider = panel.get_by_role_and_label(Role::Slider, "Volume").rect();
        assert!(place.bottom() < slider.top(), "{place}");
    }

    #[test]
    fn the_settings_work_and_the_window_keeps_its_size() {
        let mut panel = open(many());
        let height = panel.state().height;
        click(&mut panel, "Settings");
        assert_eq!(panel.state().height, height);
        for (name, change) in [
            ("Release sounds", ToEngine::SetReleaseSounds(false)),
            ("Release sounds", ToEngine::SetReleaseSounds(true)),
            ("Start with Windows", ToEngine::SetStartWithWindows(true)),
            ("Look for updates", ToEngine::SetLookForUpdates(false)),
            ("Exit Klybbi", ToEngine::Exit),
        ] {
            click(&mut panel, name);
            assert_eq!(changes(&mut panel), [change]);
        }
        click(&mut panel, "Back");
        assert!(panel.query_by_label("Switch 20").is_some());

        click(&mut panel, "Settings");
        click(&mut panel, "Mute for 1 hour");
        assert_eq!(changes(&mut panel), [ToEngine::MuteForAnHour]);
        assert!(panel.query_by_label("Switch 20").is_some());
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
        let panel = open(state());
        assert!(panel.query_by_label("Update to 9.1.0").is_none());

        let mut panel = open(State {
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
        assert_eq!(changes(&mut panel), []);
    }

    fn turn(panel: &mut Harness<'_, Panel>, over: Rect, lines: f32) {
        panel.hover_at(over.center());
        panel.run();
        panel.event(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, lines),
            phase: eframe::egui::TouchPhase::Move,
            modifiers: eframe::egui::Modifiers::NONE,
        });
        // egui animates turning for a while, so `run` would wait too long.
        panel.run_steps(30);
    }

    #[test]
    fn the_volume_works_with_the_wheel_and_stays_in_range() {
        let mut panel = open(state());
        let slider = panel.get_by_role_and_label(Role::Slider, "Volume").rect();
        assert!(panel.query_by_label("80%").is_none());
        for (lines, volume) in [
            (1.0, Some(84)),
            (100.0, Some(100)),
            (1.0, None),
            (-100.0, Some(0)),
        ] {
            turn(&mut panel, slider, lines);
            let expected: Vec<_> = volume.into_iter().map(ToEngine::SetVolume).collect();
            assert_eq!(changes(&mut panel), expected);
        }
        assert!(panel.query_by_label("0%").is_some());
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
        for _ in 0..7 {
            panel.key_press(Key::Tab);
            panel.run();
            let focused = panel.query_all(By::new().predicate(|node| node.is_focused()));
            seen.extend(focused.filter_map(|node| node.accesskit_node().label()));
        }
        let all = [
            "Settings",
            "Klybbi sounds",
            "Custard",
            "Bamboo",
            "Pepper",
            "Thunder",
            "Volume",
        ];
        assert_eq!(seen, all);

        for _ in 0..4 {
            panel.key_press(Key::Tab);
            panel.run();
        }
        panel.key_press(Key::Enter);
        panel.run();
        assert_eq!(changes(&mut panel), [ToEngine::Pick("bamboo".into())]);
    }
}
