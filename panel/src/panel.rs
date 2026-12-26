//! The corner panel: the main page, and the page with all switches.

use crate::theme::{Colors, EDGE, GAP, SMALL, SMALL_GAP, TEXT, TITLE, medium, regular};
use crate::widgets::{self, Look, colors, key, row, slider, switch, text, word_key};
use eframe::egui::{
    Align2, Color32, Event, Frame, Margin, MouseWheelUnit, Rect, Stroke, StrokeKind, Ui, pos2, vec2,
};
use klybbi_link::{Group, MOST_FAVORITES, State, SwitchInfo, ToEngine};

/// How much one step of the mouse wheel changes the volume.
const WHEEL_STEP: f32 = 4.0;

const KEY: f32 = 44.0;
const LINE: f32 = 40.0;

const GROUPS: [(Group, &str); 5] = [
    (Group::Creamy, "Creamy"),
    (Group::Thocky, "Thocky"),
    (Group::Clacky, "Clacky"),
    (Group::Clicky, "Clicky"),
    (Group::Quiet, "Quiet and special"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Main,
    Switches,
}

pub struct Panel {
    pub state: State,
    /// Stays open when the user clicks somewhere else.
    pub pinned: bool,
    page: Page,
    /// Part of a wheel step that wasn't enough to change the volume.
    wheel: f32,
    /// What the user changed, for the engine.
    pub changes: Vec<ToEngine>,
}

impl Panel {
    pub fn new(state: State) -> Self {
        Self {
            state,
            pinned: false,
            page: Page::Main,
            wheel: 0.0,
            changes: Vec::new(),
        }
    }

    /// Goes back to the main page. `false` if it is already there.
    pub fn back(&mut self) -> bool {
        std::mem::replace(&mut self.page, Page::Main) != Page::Main
    }

    /// Draws the panel and returns the height it needs.
    pub fn ui(&mut self, ui: &mut Ui) -> f32 {
        let frame = Frame::NONE.inner_margin(Margin::same(EDGE as i8));
        let shown = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            match self.page {
                Page::Main => self.main_page(ui),
                Page::Switches => self.switches_page(ui),
            }
        });
        shown.response.rect.height()
    }

    fn sounding(&self) -> bool {
        self.state.on && !self.state.muted_for_now
    }

    fn chosen(&self) -> Option<&SwitchInfo> {
        let mut switches = self.state.switches.iter();
        switches.find(|switch| switch.id == self.state.switch)
    }

    /// Color means sound, so it is gray while Klybbi is quiet.
    fn color_of(&self, switch: &SwitchInfo, colors: &Colors) -> Color32 {
        if self.sounding() {
            colors.group(switch.group)
        } else {
            colors.quiet
        }
    }

    fn main_page(&mut self, ui: &mut Ui) {
        self.header(ui);
        ui.add_space(GAP);
        if self.state.first_time {
            let note = "Klybbi lives beside the clock. If you don't see its icon, click ^ and \
                        drag it next to the clock.\n\nIt hears key presses only to play sounds. \
                        It never saves or sends what you type.";
            if self.note(ui, "Welcome to Klybbi", note, "Got it") {
                self.state.first_time = false;
                self.changes.push(ToEngine::Understood);
            }
            ui.add_space(GAP);
        } else if self.state.on && self.state.muted_for_now {
            let note = "You muted Klybbi for an hour.";
            if self.note(ui, "Quiet for now", note, "Turn sound on") {
                self.set_on(true);
            }
            ui.add_space(GAP);
        }
        self.favorites(ui);
        ui.add_space(SMALL_GAP);
        self.all_switches_key(ui);
        ui.add_space(GAP);
        self.volume(ui);
        ui.add_space(GAP / 2.0);
        let line = row(ui, 1.0);
        ui.painter().rect_filled(line, 0.0, colors(ui).line);
        ui.add_space(GAP / 2.0);
        self.release_sounds(ui);
    }

    fn header(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, KEY);
        text(
            ui,
            place,
            Align2::LEFT_CENTER,
            "Klybbi",
            medium(TITLE),
            colors.text,
        );

        let power = place.with_min_x(place.right() - 76.0);
        let pin = Rect::from_min_size(
            pos2(power.left() - SMALL_GAP - KEY, place.top()),
            vec2(KEY, KEY),
        );
        let look = Look::Toggle(self.pinned, colors.text);
        if key(ui, pin, "Keep this panel open", &look, widgets::pin).clicked() {
            self.pinned = !self.pinned;
        }

        let color = self
            .chosen()
            .map_or(colors.quiet, |switch| self.color_of(switch, colors));
        let word = match (self.state.on, self.state.muted_for_now) {
            (true, false) => "On",
            (true, true) => "Quiet",
            (false, _) => "Off",
        };
        let look = Look::Toggle(self.state.on, color);
        if word_key(ui, power, "Klybbi sounds", word, medium(TEXT), &look).clicked() {
            self.set_on(!self.sounding());
        }
    }

    /// A message with one button. `true` when it is clicked.
    fn note(&self, ui: &mut Ui, title: &str, words: &str, button: &str) -> bool {
        const INSIDE: f32 = 14.0;
        let colors = colors(ui);
        let width = ui.available_width() - 2.0 * INSIDE;
        let words_shown = {
            let painter = ui.painter();
            painter.layout(words.into(), regular(TEXT), colors.text, width)
        };
        let words_height = words_shown.size().y;
        let place = row(ui, INSIDE * 2.0 + 24.0 + words_height + 12.0 + KEY);
        let line = Stroke::new(1.0, colors.line);
        ui.painter()
            .rect(place, 8.0, colors.key, line, StrokeKind::Inside);

        let inside = place.shrink(INSIDE);
        text(
            ui,
            inside.with_max_y(inside.top() + 20.0),
            Align2::LEFT_CENTER,
            title,
            medium(TEXT),
            colors.text,
        );
        let words_place =
            Rect::from_min_size(inside.min + vec2(0.0, 24.0), vec2(width, words_height));
        ui.painter()
            .galley(words_place.min, words_shown, colors.text);
        widgets::read_aloud(ui, words_place, words);
        let place = inside.with_min_y(inside.bottom() - KEY);
        word_key(ui, place, button, button, regular(TEXT), &Look::Plain).clicked()
    }

    fn favorites(&mut self, ui: &mut Ui) {
        let place = row(ui, 68.0);
        let count = MOST_FAVORITES as f32;
        let width = (place.width() - SMALL_GAP * (count - 1.0)) / count;
        let favorites = self.state.favorites.iter();
        let favorites: Vec<_> = favorites
            .filter_map(|id| self.state.switches.iter().find(|switch| switch.id == *id))
            .cloned()
            .collect();
        for (index, favorite) in favorites.iter().enumerate() {
            let left = place.left() + index as f32 * (width + SMALL_GAP);
            let place = Rect::from_min_size(pos2(left, place.top()), vec2(width, place.height()));
            let (_, group) = GROUPS
                .iter()
                .find(|(group, _)| *group == favorite.group)
                .unwrap_or(&GROUPS[4]);
            let group = if favorite.group == Group::Quiet {
                "Quiet"
            } else {
                *group
            };
            self.switch_key(ui, place, favorite, group);
        }
        if favorites.is_empty() {
            let colors = colors(ui);
            text(
                ui,
                place,
                Align2::LEFT_CENTER,
                "Your favorite switches show here.",
                regular(TEXT),
                colors.quiet,
            );
        }
    }

    /// The key of one switch, with its name and one more line.
    fn switch_key(&mut self, ui: &Ui, place: Rect, switch: &SwitchInfo, below: &str) {
        let color = self.color_of(switch, colors(ui));
        let look = Look::Toggle(switch.id == self.state.switch, color);
        let clicked = key(ui, place, &switch.name, &look, |painter, place, color| {
            let painter = painter.with_clip_rect(place.shrink(1.0));
            let at = place.left_center() + vec2(11.0, 0.0);
            painter.text(at, Align2::LEFT_BOTTOM, &switch.name, medium(TEXT), color);
            painter.text(
                at + vec2(0.0, 2.0),
                Align2::LEFT_TOP,
                below,
                regular(SMALL),
                color,
            );
        });
        if clicked.clicked() {
            self.state.switch.clone_from(&switch.id);
            self.changes.push(ToEngine::Pick(switch.id.clone()));
        }
    }

    fn all_switches_key(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, KEY);
        let words = format!("All {} switches", self.state.switches.len());
        // A chosen switch that isn't a favorite would otherwise not show anywhere.
        let elsewhere = self
            .chosen()
            .filter(|switch| !self.state.favorites.contains(&switch.id));
        let clicked = key(ui, place, &words, &Look::Plain, |painter, place, color| {
            let place = place.shrink2(vec2(13.0, 0.0));
            painter.text(
                place.left_center(),
                Align2::LEFT_CENTER,
                &words,
                regular(TEXT),
                color,
            );
            if let Some(switch) = elsewhere {
                let name = painter.text(
                    place.right_center(),
                    Align2::RIGHT_CENTER,
                    &switch.name,
                    medium(TEXT),
                    color,
                );
                let dot = name.left_center() - vec2(12.0, 0.0);
                painter.circle_filled(dot, 5.0, self.color_of(switch, colors));
            }
        });
        if clicked.clicked() {
            self.page = Page::Switches;
        }
    }

    fn volume(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, LINE);
        text(
            ui,
            place,
            Align2::LEFT_CENTER,
            "Volume",
            regular(TEXT),
            colors.text,
        );
        let before = self.state.volume;
        let rail = Rect::from_min_max(
            pos2(place.left() + 72.0, place.top()),
            pos2(place.right() - 40.0, place.bottom()),
        );
        slider(ui, rail, "Volume", &mut self.state.volume);
        self.volume_by_wheel(ui);
        let number = self.state.volume.to_string();
        ui.painter().text(
            place.right_center(),
            Align2::RIGHT_CENTER,
            number,
            regular(TEXT),
            colors.quiet,
        );
        if self.state.volume != before {
            self.changes.push(ToEngine::SetVolume(self.state.volume));
        }
    }

    /// The wheel changes the volume anywhere on this page.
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

    fn release_sounds(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, LINE);
        text(
            ui,
            place,
            Align2::LEFT_CENTER,
            "Release sounds",
            regular(TEXT),
            colors.text,
        );
        let place = Rect::from_center_size(
            pos2(place.right() - 32.0, place.center().y),
            vec2(64.0, 36.0),
        );
        if switch(ui, place, "Release sounds", self.state.release_sounds).clicked() {
            self.state.release_sounds = !self.state.release_sounds;
            let on = self.state.release_sounds;
            self.changes.push(ToEngine::SetReleaseSounds(on));
        }
    }

    fn set_on(&mut self, on: bool) {
        self.state.on = on;
        self.state.muted_for_now = false;
        self.changes.push(ToEngine::SetOn(on));
    }

    fn switches_page(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, KEY);
        let back = place.with_max_x(place.left() + KEY);
        let title = place.with_min_x(back.right() + 14.0);
        if key(ui, back, "Back", &Look::Plain, widgets::arrow_back).clicked() {
            self.page = Page::Main;
        }
        text(
            ui,
            title,
            Align2::LEFT_CENTER,
            "Switches",
            medium(TITLE),
            colors.text,
        );

        let switches = self.state.switches.clone();
        for (group, name) in GROUPS {
            let mut in_group = switches.iter().filter(|s| s.group == group).peekable();
            if in_group.peek().is_none() {
                continue;
            }
            ui.add_space(GAP);
            let place = row(ui, 20.0);
            text(
                ui,
                place,
                Align2::LEFT_CENTER,
                name,
                medium(TEXT),
                colors.text,
            );
            for switch in in_group {
                ui.add_space(SMALL_GAP);
                let place = row(ui, 60.0);
                let star = place.with_min_x(place.right() - KEY);
                let place = place.with_max_x(star.left() - SMALL_GAP);
                self.switch_key(ui, place, switch, switch.description.trim_end_matches('.'));
                self.favorite_key(ui, star, switch);
            }
        }
        ui.add_space(GAP);
        let place = row(ui, 20.0);
        let words = "Your last 3 stars show on the first page.";
        text(
            ui,
            place,
            Align2::LEFT_CENTER,
            words,
            regular(SMALL),
            colors.quiet,
        );
    }

    fn favorite_key(&mut self, ui: &Ui, place: Rect, switch: &SwitchInfo) {
        let favorites = &mut self.state.favorites;
        let is_favorite = favorites.contains(&switch.id);
        let name = format!("{} is a favorite", switch.name);
        let response = key(
            ui,
            place,
            &name,
            &Look::Marked(is_favorite),
            |painter, place, color| {
                widgets::star(painter, place.center(), color, is_favorite);
            },
        );
        if response.clicked() {
            if is_favorite {
                favorites.retain(|favorite| *favorite != switch.id);
            } else {
                favorites.push(switch.id.clone());
                // There is room for three, so the oldest one leaves.
                let too_many = favorites.len().saturating_sub(MOST_FAVORITES);
                favorites.drain(..too_many);
            }
            self.changes.push(ToEngine::SetFavorites(favorites.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use eframe::egui::Key;
    use eframe::egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    fn state() -> State {
        let switch = |id: &str, name: &str, group, from: &str| SwitchInfo {
            id: id.into(),
            name: name.into(),
            group,
            description: format!("Recorded from {from}."),
        };
        State {
            on: true,
            muted_for_now: false,
            volume: 80,
            release_sounds: true,
            switch: "custard".into(),
            favorites: ["custard", "bamboo", "thunder"].map(Into::into).into(),
            switches: vec![
                switch("bamboo", "Bamboo", Group::Thocky, "Holy Panda"),
                switch("custard", "Custard", Group::Creamy, "NovelKeys Cream"),
                switch("pepper", "Pepper", Group::Clacky, "Cherry MX Black"),
                switch("thunder", "Thunder", Group::Clicky, "Kailh Box Navy"),
            ],
            first_time: false,
        }
    }

    fn open(state: State) -> Harness<'static, Panel> {
        let harness = Harness::builder().with_size(vec2(theme::WIDTH, 700.0));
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
    fn picking_a_favorite_changes_the_switch() {
        let mut panel = open(state());
        click(&mut panel, "Thunder");
        assert_eq!(changes(&mut panel), [ToEngine::Pick("thunder".into())]);
        assert_eq!(panel.state().state.switch, "thunder");
    }

    #[test]
    fn every_switch_can_be_picked_from_the_list() {
        let mut panel = open(state());
        click(&mut panel, "All 4 switches");
        for (id, name) in [
            ("pepper", "Pepper"),
            ("bamboo", "Bamboo"),
            ("custard", "Custard"),
        ] {
            click(&mut panel, name);
            assert_eq!(changes(&mut panel), [ToEngine::Pick(id.into())]);
        }
        click(&mut panel, "Back");
        assert!(panel.query_by_label("All 4 switches").is_some());
    }

    #[test]
    fn a_fourth_favorite_replaces_the_oldest() {
        let mut panel = open(state());
        click(&mut panel, "All 4 switches");
        let favorites = |ids: &[&str]| {
            [ToEngine::SetFavorites(
                ids.iter().map(ToString::to_string).collect(),
            )]
        };
        click(&mut panel, "Pepper is a favorite");
        assert_eq!(
            changes(&mut panel),
            favorites(&["bamboo", "thunder", "pepper"])
        );
        click(&mut panel, "Thunder is a favorite");
        assert_eq!(changes(&mut panel), favorites(&["bamboo", "pepper"]));
    }

    #[test]
    fn on_and_release_sounds_can_be_turned_off_and_on() {
        let mut panel = open(state());
        for on in [false, true] {
            click(&mut panel, "Klybbi sounds");
            click(&mut panel, "Release sounds");
            let expected = [ToEngine::SetOn(on), ToEngine::SetReleaseSounds(on)];
            assert_eq!(changes(&mut panel), expected);
        }
    }

    #[test]
    fn sound_comes_back_from_mute_for_an_hour() {
        for button in ["Turn sound on", "Klybbi sounds"] {
            let mut panel = open(State {
                muted_for_now: true,
                ..state()
            });
            click(&mut panel, button);
            assert_eq!(changes(&mut panel), [ToEngine::SetOn(true)]);
            assert!(panel.query_by_label("Turn sound on").is_none());
        }
    }

    #[test]
    fn new_users_see_where_the_icon_is_until_they_click() {
        let mut panel = open(State {
            first_time: true,
            ..state()
        });
        assert!(panel.query_by_label("Welcome to Klybbi").is_some());
        click(&mut panel, "Got it");
        assert_eq!(changes(&mut panel), [ToEngine::Understood]);
        assert!(panel.query_by_label("Welcome to Klybbi").is_none());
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
        for _ in 0..12 {
            panel.key_press(Key::Tab);
            panel.run();
            let focused = panel
                .query_all(egui_kittest::kittest::By::new().predicate(|node| node.is_focused()));
            let focused: Vec<_> = focused
                .filter_map(|node| node.accesskit_node().label())
                .collect();
            seen.extend(focused);
        }
        for name in [
            "Keep this panel open",
            "Klybbi sounds",
            "Custard",
            "Bamboo",
            "Thunder",
            "All 4 switches",
            "Volume",
            "Release sounds",
        ] {
            assert!(
                seen.iter().any(|seen| seen == name),
                "{name} is not in {seen:?}"
            );
        }
    }
}
