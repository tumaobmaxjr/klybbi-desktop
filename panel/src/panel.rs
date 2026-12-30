//! The corner panel: on or off, the switches and the volume. It is a small menu, so
//! everything else is behind the three dots, and in the icon's right-click menu.

use crate::designer::{Designer, HEADER};
use crate::theme::{EDGE, ON_LIT, SMALL, TEXT, WIDTH, install, lit, medium, regular};
use crate::widgets::{
    EDIT, ICON, Look, NAME, PAD, TILE_ROUND, back, chosen_field, colors, cut_corners, dots, edit,
    glide, loudspeaker, mascot, new_row, paragraph, pill, row, setting, slider, switch_row, text,
    tile,
};
use eframe::egui::style::{ScrollFadeStyle, ScrollStyle};
use eframe::egui::{
    Align2, Context, Event, Frame, Margin, MouseWheelUnit, Pos2, RawInput, Rect, ScrollArea, Ui,
    UiBuilder, pos2, vec2,
};
use klybbi_link::{Group, State, SwitchInfo, ToEngine, Version};

/// How much one step of the mouse wheel changes the volume.
const WHEEL_STEP: f32 = 4.0;

const SWITCH: f32 = 36.0;
const VOLUME: f32 = 32.0;
/// The name of a group above its switches.
const HEADING: f32 = 24.0;
/// The most room that the list of switches gets, so the panel stays small. It ends in the
/// middle of a switch, which shows that there are more.
const LIST: f32 = 238.0;
/// Between the parts of the panel.
const GAP: f32 = 6.0;

/// Where text starts inside a row.
const INSIDE: f32 = 8.0;
/// Between the text of a switch and the end of its line.
const END: f32 = 10.0;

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

/// What is open.
enum Page {
    Switches,
    Settings,
    /// The sliders of the chosen sound.
    Designer(Designer),
}

pub struct Panel {
    state: State,
    pub update: Update,
    page: Page,
    /// The user wants a new sound, and the engine is making it.
    wants_new: bool,
    /// The list has to show the chosen switch.
    find_chosen: bool,
    /// All pages are as high as the switches, so the window doesn't jump.
    height: f32,
    /// Part of a wheel step that wasn't enough to change the volume.
    wheel: f32,
    /// What the user changed, for the engine.
    changes: Vec<ToEngine>,
    /// How many of them the engine got.
    sent: u32,
}

impl Panel {
    pub fn new(state: State) -> Self {
        Self {
            state,
            update: Update::No,
            page: Page::Switches,
            wants_new: false,
            find_chosen: true,
            height: 0.0,
            wheel: 0.0,
            changes: Vec::new(),
            sent: 0,
        }
    }

    /// What the engine has to hear.
    pub fn take_changes(&mut self) -> Vec<ToEngine> {
        let changes = std::mem::take(&mut self.changes);
        let by_user = changes.iter().filter(|change| **change != ToEngine::Again);
        self.sent += by_user.count() as u32;
        changes
    }

    /// Lays the panel out once without a window, so the window has the right size at once.
    pub fn measure(&mut self) -> f32 {
        let ctx = Context::default();
        install(&ctx);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 2_000.0))),
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            self.ui(ui);
        });
        // Nobody saw it.
        self.find_chosen = true;
        self.height
    }

    /// Names that people wrote, so they can be in any language.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let switches = self.state.switches.iter();
        switches.flat_map(|switch| [switch.name.as_str(), &switch.real])
    }

    /// Something changed in the engine.
    pub fn hear(&mut self, state: State) {
        if state.heard < self.sent {
            // It doesn't know yet what the user did last, and must not undo that.
            self.changes.push(ToEngine::Again);
            return;
        }
        // More sounds above the chosen switch would move it out of sight.
        self.find_chosen |= state.switches.len() != self.state.switches.len();
        let is_other = state.switch != self.state.switch;
        self.state = state;

        if self.wants_new {
            // All that the user did is done, so this is the new one.
            self.wants_new = false;
            self.open_designer();
        } else if let Page::Designer(designer) = &self.page
            && !self.chosen().is_some_and(|chosen| designer.shows(chosen))
        {
            // Another program changed this sound, or it is gone, and then the sliders must not
            // change another one.
            self.page = Page::Switches;
            if !is_other {
                self.open_designer();
            }
        }
    }

    /// Draws the panel and returns the height it needs.
    pub fn ui(&mut self, ui: &mut Ui) -> f32 {
        let frame = Frame::NONE.inner_margin(Margin::same(EDGE as i8));
        let shown = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let top = ui.cursor().top();
            // The page puts itself back if it stays open.
            match std::mem::replace(&mut self.page, Page::Switches) {
                Page::Switches => self.switches(ui),
                Page::Settings => self.settings(ui, top),
                Page::Designer(designer) => self.designer(ui, designer),
            }
            let bottom = top + self.height - 2.0 * EDGE;
            if !matches!(self.page, Page::Switches) {
                ui.add_space((bottom - ui.cursor().top()).max(0.0));
            }
        });
        self.height = shown.response.rect.height();
        self.height
    }

    fn switches(&mut self, ui: &mut Ui) {
        self.header(ui);
        ui.add_space(GAP);
        if self.state.first_time {
            self.welcome(ui);
        }
        self.list(ui);
        ui.add_space(GAP);
        self.volume(ui);
        self.offer_update(ui);
    }

    fn designer(&mut self, ui: &mut Ui, mut designer: Designer) {
        let (sounding, unsaved) = (self.sounding(), self.state.unsaved);
        let id = &self.state.switch;
        let stays = designer.ui(ui, id, sounding, unsaved, &mut self.changes);
        // The list shows it at once.
        let mut switches = self.state.switches.iter_mut();
        if let Some(chosen) = switches.find(|switch| switch.id == *id) {
            chosen.design = Some(designer.values());
            chosen.group = designer.group();
            chosen.name = designer.name();
        }
        if let Some(ToEngine::DeleteSound(id)) = self.changes.last() {
            self.state.switches.retain(|switch| switch.id != *id);
        }
        if stays {
            self.page = Page::Designer(designer);
        } else {
            self.find_chosen = true;
        }
    }

    /// Opens the sliders of the chosen sound.
    fn open_designer(&mut self) {
        let chosen = self.chosen();
        let designer = chosen.and_then(|switch| Some(Designer::new(&switch.name, switch.design?)));
        if let Some(designer) = designer {
            self.page = Page::Designer(designer);
        }
    }

    fn chosen(&self) -> Option<&SwitchInfo> {
        let mut switches = self.state.switches.iter();
        switches.find(|switch| switch.id == self.state.switch)
    }

    fn sounding(&self) -> bool {
        self.state.on && !self.state.muted_for_now
    }

    /// How the chosen switch sounds. Color means sound, so it is gray while Klybbi is quiet.
    fn group(&self) -> Group {
        match self.chosen() {
            Some(switch) if self.sounding() => switch.group,
            _ => Group::Quiet,
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        let place = row(ui, HEADER);
        // In line with the drawn switches and their names.
        let middle = pos2(place.left() + PAD + ICON, place.center().y);
        let blob = Rect::from_center_size(middle, vec2(24.0, 19.0));
        mascot(ui, blob, !self.sounding());
        let name = place.with_min_x(place.left() + PAD + NAME);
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
            self.page = Page::Settings;
        }
        let place = Rect::from_center_size(
            pos2(place.right() - 26.0, place.center().y),
            vec2(52.0, 28.0),
        );
        let word = match (self.state.on, self.state.muted_for_now) {
            (true, false) => "On",
            (true, true) => "Muted",
            (false, _) => "Off",
        };
        let look = Look::Toggle(self.sounding(), lit(self.group()), ON_LIT);
        if pill(ui, place, "Klybbi sounds", word, &look).clicked() {
            self.state.on = !self.sounding();
            self.state.muted_for_now = false;
            self.changes.push(ToEngine::SetOn(self.state.on));
        }
    }

    fn welcome(&mut self, ui: &mut Ui) {
        let colors = colors(ui);
        paragraph(ui, INSIDE, WELCOME, colors.text);
        ui.add_space(10.0);
        let place = row(ui, 32.0).shrink2(vec2(INSIDE, 0.0));
        if pill(ui, place, "Got it", "Got it", &Look::Main).clicked() {
            self.state.first_time = false;
            self.changes.push(ToEngine::Understood);
        }
        ui.add_space(10.0);
    }

    fn offer_update(&mut self, ui: &mut Ui) {
        let Some(version) = self.state.newer else {
            return;
        };
        ui.add_space(GAP);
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
            let place = row(ui, 32.0).shrink2(vec2(INSIDE, 0.0));
            if pill(ui, place, &word, &word, &Look::Main).clicked() {
                self.update = Update::Asked;
            }
        }
        ui.add_space(4.0);
    }

    /// Everything that is not needed every day.
    fn settings(&mut self, ui: &mut Ui, top: f32) {
        let place = row(ui, HEADER);
        let mut stays = !back(ui, place, "Settings").clicked();
        ui.add_space(GAP);

        let state = &mut self.state;
        let switches = [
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
        ];
        let places = in_tile(ui, switches.len());
        for ((name, on, change), place) in switches.into_iter().zip(places) {
            if setting(ui, place, name, Some(*on)).clicked() {
                *on = !*on;
                self.changes.push(change(*on));
            }
        }
        ui.add_space(GAP);
        let mute = ("Mute for 1 hour", ToEngine::MuteForAnHour);
        let exit = ("Exit Klybbi", ToEngine::Exit);
        let actions = if self.sounding() {
            vec![mute, exit]
        } else {
            vec![exit]
        };
        let places = in_tile(ui, actions.len());
        for ((name, change), place) in actions.into_iter().zip(places) {
            if setting(ui, place, name, None).clicked() {
                stays = change == ToEngine::Exit;
                self.changes.push(change);
            }
        }
        if stays {
            self.page = Page::Settings;
        }

        let bottom = top + self.height - 2.0 * EDGE;
        ui.add_space((bottom - ui.cursor().top() - HEADING).max(0.0));
        let place = row(ui, HEADING);
        text(
            ui,
            place.with_min_x(place.left() + PAD + 10.0),
            Align2::LEFT_CENTER,
            &format!("Version {}", Version::this()),
            regular(SMALL),
            colors(ui).quiet,
        );
    }

    /// The user's own sounds, and then the switches by how they sound. It scrolls when there
    /// are many.
    fn list(&mut self, ui: &mut Ui) {
        let mut switches = self.state.switches.clone();
        switches.sort_by_cached_key(|switch| {
            let group = (!switch.yours).then_some(switch.group);
            (group, switch.name.to_lowercase(), switch.id.clone())
        });
        let starts_group = |index: usize| {
            let group = switches[index].group;
            let before = index.checked_sub(1).map(|index| &switches[index]);
            let is_same = before.is_some_and(|before| !before.yours && before.group == group);
            !switches[index].yours && !is_same
        };

        let mut whole = PAD + HEADING + SWITCH;
        let mut chosen = whole;
        for (index, switch) in switches.iter().enumerate() {
            whole += if starts_group(index) { HEADING } else { 0.0 };
            if switch.id == self.state.switch {
                chosen = whole;
            }
            whole += SWITCH;
        }
        whole += PAD;

        let place = row(ui, LIST.min(whole));
        tile(ui, place);
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            ui.visuals_mut().clip_rect_margin = 0.0;
            ui.spacing_mut().scroll = SCROLL;
            // In the empty edge of the box, away from its round corners.
            let bar = place.shrink2(vec2(0.0, TILE_ROUND - PAD));
            let mut area = ScrollArea::vertical()
                .auto_shrink(false)
                .scroll_bar_rect(bar);
            if std::mem::replace(&mut self.find_chosen, false) {
                // In the middle, unless it is in sight from the top.
                let in_sight = chosen + SWITCH + PAD <= place.height();
                let above = (place.height() - SWITCH) / 2.0;
                let most = whole - place.height();
                let offset = if in_sight { 0.0 } else { chosen - above };
                area = area.vertical_scroll_offset(offset.clamp(0.0, most));
            }
            area.show(ui, |ui| {
                let top = ui.cursor().top();
                let field = glide(ui, ui.id().with("chosen"), chosen);
                let field = Rect::from_min_size(
                    pos2(place.left(), top + field),
                    vec2(place.width(), SWITCH),
                );
                chosen_field(ui, field.shrink2(vec2(PAD, 0.0)));
                ui.add_space(PAD);
                heading(ui, "Yours");
                self.new_sound(ui);
                for (index, switch) in switches.iter().enumerate() {
                    if starts_group(index) {
                        heading(ui, group(switch.group));
                    }
                    // Two sounds may have the same name.
                    ui.push_id(&switch.id, |ui| self.switch(ui, switch));
                }
                ui.add_space(PAD);
            });
        });
        cut_corners(ui, place);
    }

    fn new_sound(&mut self, ui: &mut Ui) {
        let place = row(ui, SWITCH).shrink2(vec2(PAD, 0.0));
        let shown = new_row(ui, place, "New sound");
        if shown.gained_focus() {
            ui.scroll_to_rect(place, None);
        }
        // It opens when the engine has made it.
        if shown.clicked() && !self.wants_new {
            self.wants_new = true;
            self.changes.push(ToEngine::NewSound);
        }
    }

    fn switch(&mut self, ui: &mut Ui, switch: &SwitchInfo) {
        let chosen = switch.id == self.state.switch;
        let color = colors(ui).group(self.group());
        let place = row(ui, SWITCH).shrink2(vec2(PAD, 0.0));
        let (real, free) = if switch.design.is_some() {
            ("", EDIT)
        } else {
            (switch.real.as_str(), END)
        };
        let shown = switch_row(ui, place, &switch.name, real, free, chosen, color);
        let mut has_focus = shown.gained_focus();
        let mut opens = false;
        if switch.design.is_some() {
            let shown = edit(ui, place, &format!("Edit {}", switch.name), chosen);
            has_focus |= shown.gained_focus();
            opens = shown.clicked();
        }
        if has_focus {
            ui.scroll_to_rect(place, None);
        }
        if opens || shown.clicked() {
            self.wants_new = false;
            self.state.switch.clone_from(&switch.id);
            // Also if it is chosen already, so the engine knows which sound changes.
            self.changes.push(ToEngine::Pick(switch.id.clone()));
        }
        if opens {
            self.open_designer();
        }
    }

    fn volume(&mut self, ui: &mut Ui) {
        let place = row(ui, VOLUME);
        let here = ui.rect_contains_pointer(place);
        let before = self.state.volume;
        let rail = Rect::from_min_max(
            pos2(place.left() + PAD + NAME, place.top()),
            pos2(place.right() - INSIDE, place.bottom()),
        );
        // Not in the color of the switch, because this is not about how it sounds.
        let color = colors(ui).quiet;
        let slider = slider(ui, rail, "Volume", &mut self.state.volume, color);
        if here {
            self.volume_by_wheel(ui);
        }
        let icon = pos2(place.left() + PAD + ICON, place.center().y);
        // How loud it is only matters while changing it.
        if here || slider.dragged() || slider.has_focus() {
            text(
                ui,
                Rect::from_center_size(icon, vec2(2.0 * ICON, VOLUME)),
                Align2::CENTER_CENTER,
                &format!("{}%", self.state.volume),
                regular(SMALL),
                colors(ui).quiet,
            );
        } else {
            loudspeaker(ui, icon, !self.sounding());
        }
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

/// Thin, and wider under the pointer. It never covers the name of a switch.
const SCROLL: ScrollStyle = ScrollStyle {
    floating: true,
    content_margin: Margin::ZERO,
    bar_width: 4.0,
    handle_min_length: 24.0,
    bar_inner_margin: 0.0,
    bar_outer_margin: 1.0,
    floating_width: 2.0,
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
        place.with_min_x(place.left() + PAD + 10.0),
        Align2::LEFT_CENTER,
        words,
        regular(SMALL),
        colors(ui).quiet,
    );
}

/// A box with this many settings, and the place of each one.
fn in_tile(ui: &mut Ui, count: usize) -> impl Iterator<Item = Rect> + use<> {
    let place = row(ui, SWITCH * count as f32 + 2.0 * PAD);
    tile(ui, place);
    let inside = place.shrink(PAD);
    (0..count).map(move |index| {
        let down = vec2(0.0, SWITCH * index as f32);
        Rect::from_min_size(inside.min + down, vec2(inside.width(), SWITCH))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use crate::widgets::both_names;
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
            yours: false,
            design: None,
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
            unsaved: false,
            heard: 0,
        }
    }

    const SLIDERS: [u8; 6] = [45, 0, 25, 4, 45, 38];

    fn mine(name: &str) -> SwitchInfo {
        SwitchInfo {
            id: format!("C:\\Klybbi Sounds\\{name}.zip"),
            name: name.into(),
            real: String::new(),
            group: Group::Creamy,
            yours: true,
            design: Some(SLIDERS),
        }
    }

    /// With two sounds that the user made, and the second one chosen.
    fn with_mine() -> State {
        let mut state = state();
        state.switches.extend([mine("Cloud"), mine("Rain")]);
        state.switch = mine("Rain").id;
        state
    }

    /// Our name and the real name of a switch share one line.
    #[test]
    fn both_names_of_every_switch_fit() {
        let ctx = eframe::egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            let room = theme::WIDTH - 2.0 * theme::EDGE - 2.0 * PAD - NAME - END;
            let mut count = 0;
            for folder in std::fs::read_dir("../profiles").unwrap() {
                let file = folder.unwrap().path().join("profile.toml");
                let file = std::fs::read_to_string(file).unwrap();
                let value = |name: &str| {
                    let mut lines = file.lines();
                    let line = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(" = "));
                    line.unwrap().trim_matches('"').to_owned()
                };
                let (name, real) = (value("name"), value("description"));
                let real = real.strip_prefix("Recorded from ").unwrap();
                let names = both_names(ui, room, &name, real.trim_end_matches('.'));
                assert!(names.iter().all(|name| !name.elided), "{name}, {real}");
                count += 1;
            }
            assert!(count >= 18);

            // Packs from other people can say anything.
            let long = "A very long name that never fits in one line";
            for (name, real) in [(long, ""), (long, "Real"), ("Rain", long), (long, long)] {
                let [name, real] = both_names(ui, room, name, real);
                assert!(name.elided || real.elided);
                assert!(name.size().x + real.size().x + 6.0 <= room + 0.1);
                assert!(name.size().x > 20.0);
            }
        });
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
            yours: false,
            design: None,
        });
        State {
            switches: switches.collect(),
            switch: "20".into(),
            ..state()
        }
    }

    fn open(state: State) -> Harness<'static, Panel> {
        let mut panel = Panel::new(state);
        let height = panel.measure();
        // The test tool leaves 8 points free on all sides.
        let harness = Harness::builder().with_size(vec2(theme::WIDTH + 16.0, 600.0));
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
            panel,
        );
        harness.run();
        assert_eq!(harness.state().height, height);
        harness
    }

    fn click(harness: &mut Harness<'_, Panel>, button: &str) {
        harness.get_by_role_and_label(Role::Button, button).click();
        harness.run();
    }

    /// Some switches are out of sight at first.
    fn scroll_to(harness: &mut Harness<'_, Panel>, button: &str) {
        harness
            .get_by_role_and_label(Role::Button, button)
            .scroll_to_me();
        // It is animated, so `run` would wait too long.
        harness.run_steps(60);
    }

    fn changes(harness: &mut Harness<'_, Panel>) -> Vec<ToEngine> {
        harness.state_mut().take_changes()
    }

    /// The engine knows everything that the user did, and says this.
    fn hear(harness: &mut Harness<'_, Panel>, mut state: State) {
        changes(harness);
        let panel = harness.state_mut();
        state.heard = panel.sent;
        panel.hear(state);
        assert_eq!(panel.take_changes(), []);
        harness.run();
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
            scroll_to(&mut panel, name);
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
        assert_eq!(height(state()), height(many()));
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
    fn a_new_sound_opens_when_the_engine_has_made_it() {
        for before in [state(), with_mine()] {
            let mut panel = open(before.clone());
            click(&mut panel, "New sound");
            assert_eq!(changes(&mut panel), [ToEngine::NewSound]);
            // This is from before the click, and a second click makes no second sound.
            let mut old = before.clone();
            old.switch = "bamboo".into();
            panel.state_mut().hear(old);
            panel.run();
            click(&mut panel, "New sound");
            assert_eq!(changes(&mut panel), [ToEngine::Again]);

            let mut after = before;
            after.switches.push(mine("My sound"));
            after.switch = mine("My sound").id;
            hear(&mut panel, after);
            let name = panel.get_by_role_and_label(Role::TextInput, "Name");
            assert_eq!(name.value().as_deref(), Some("My sound"));
            assert!(panel.query_by_label("New sound").is_none());

            click(&mut panel, "Back");
            assert_eq!(changes(&mut panel), []);
            assert!(panel.query_by_label("Edit My sound").is_some());
        }
    }

    /// The engine says something just before it hears what the user did.
    #[test]
    fn old_news_never_undoes_a_click() {
        let mut panel = open(with_mine());
        click(&mut panel, "Edit Cloud");
        let picked = [ToEngine::Pick(mine("Cloud").id)];
        assert_eq!(changes(&mut panel), picked);
        // In this one, Rain is still chosen.
        let mut state = with_mine();
        state.volume = 20;
        panel.state_mut().hear(state.clone());
        panel.run();
        let name = panel.get_by_role_and_label(Role::TextInput, "Name");
        assert_eq!(name.value().as_deref(), Some("Cloud"));
        assert_eq!(panel.state().state.volume, 80);
        assert_eq!(changes(&mut panel), [ToEngine::Again]);

        // The next one knows it, and the question isn't counted.
        state.switch = mine("Cloud").id;
        state.heard = 1;
        panel.state_mut().hear(state);
        panel.run();
        assert_eq!(panel.state().state.volume, 20);
        assert_eq!(changes(&mut panel), []);
        assert!(panel.query_by_label("New sound").is_none());
    }

    #[test]
    fn every_slider_changes_the_sound() {
        let slid = |sliders| ToEngine::ChangeSound(mine("Rain").id, sliders);
        let mut panel = open(with_mine());
        click(&mut panel, "Edit Rain");
        assert_eq!(changes(&mut panel), [ToEngine::Pick(mine("Rain").id)]);
        let mut expected = SLIDERS;
        for (index, name) in ["Depth", "Click", "Body", "Spring", "Length", "Softness"]
            .into_iter()
            .enumerate()
        {
            panel.get_by_role_and_label(Role::Slider, name).focus();
            panel.run();
            panel.key_press(Key::ArrowRight);
            panel.run();
            expected[index] += 1;
            assert_eq!(changes(&mut panel), [slid(expected)]);
        }
        for _ in 0..6 {
            click(&mut panel, "Undo");
        }
        let undone = changes(&mut panel);
        assert_eq!(undone.len(), 6);
        assert_eq!(undone.last(), Some(&slid(SLIDERS)));
        click(&mut panel, "Undo");
        assert_eq!(changes(&mut panel), [], "there is nothing left to undo");
        let ctrl = eframe::egui::Modifiers::COMMAND;
        panel.key_press_modifiers(ctrl, Key::Y);
        panel.run();
        assert_eq!(changes(&mut panel).len(), 1);
        panel.key_press_modifiers(ctrl, Key::Z);
        panel.run();
        assert_eq!(changes(&mut panel), [slid(SLIDERS)]);

        click(&mut panel, "Surprise me");
        let surprise = changes(&mut panel);
        let [ToEngine::ChangeSound(_, sliders)] = surprise.as_slice() else {
            panic!("{surprise:?}");
        };
        click(&mut panel, "Back");
        let chosen = panel.state().chosen().unwrap();
        assert_eq!(chosen.design.as_ref(), Some(sliders));
    }

    #[test]
    fn the_color_follows_the_sliders() {
        let mut panel = open(with_mine());
        click(&mut panel, "Edit Rain");
        let click_slider = panel.get_by_role_and_label(Role::Slider, "Click").rect();
        assert_eq!(panel.state().group(), Group::Creamy);
        for (at, group) in [(0.9, Group::Clicky), (0.0, Group::Creamy)] {
            let at = click_slider.lerp_inside(vec2(at, 0.5));
            panel.drag_at(at);
            panel.run();
            panel.drop_at(at);
            panel.run();
            assert_eq!(panel.state().group(), group);
        }
    }

    #[test]
    fn a_sound_can_get_another_name() {
        let mut panel = open(with_mine());
        click(&mut panel, "Edit Rain");
        changes(&mut panel);
        let field = panel.get_by_role_and_label(Role::TextInput, "Name");
        field.focus();
        panel.run();
        panel.event(Event::Text("drop".into()));
        panel.run();
        let new = panel.get_by_role_and_label(Role::TextInput, "Name").value();
        let new = new.unwrap();
        assert!(new.contains("drop") && new.len() == 8, "{new}");
        let renamed = |name: &str| ToEngine::RenameSound(mine("Rain").id, name.into());
        assert_eq!(changes(&mut panel), [renamed(&new)]);

        // Without any letter, it gets the name back that it had before.
        for _ in 0..8 {
            panel.key_press(Key::End);
            panel.key_press(Key::Backspace);
            panel.run();
        }
        assert_eq!(changes(&mut panel).last(), Some(&renamed("Rain")));
        panel.key_press(Key::Enter);
        panel.run();
        let field = panel.get_by_role_and_label(Role::TextInput, "Name");
        assert_eq!(field.value().as_deref(), Some("Rain"));
        field.focus();
        panel.run();
        for _ in 0..4 {
            panel.key_press(Key::End);
            panel.key_press(Key::Backspace);
        }
        panel.event(Event::Text(new.clone()));
        panel.run();
        assert_eq!(changes(&mut panel).last(), Some(&renamed(&new)));

        // It may have to go in another file, and that must not close the page.
        let mut state = with_mine();
        state.switches.last_mut().unwrap().id = "elsewhere".into();
        state.switches.last_mut().unwrap().name.clone_from(&new);
        state.switch = "elsewhere".into();
        hear(&mut panel, state);
        click(&mut panel, "Back");
        click(&mut panel, &format!("Edit {new}"));
        assert_eq!(changes(&mut panel), [ToEngine::Pick("elsewhere".into())]);
    }

    #[test]
    fn a_deleted_sound_goes_away() {
        let mut panel = open(with_mine());
        click(&mut panel, "Edit Rain");
        changes(&mut panel);
        click(&mut panel, "Delete");
        assert_eq!(
            changes(&mut panel),
            [ToEngine::DeleteSound(mine("Rain").id)]
        );
        assert!(panel.query_by_label("New sound").is_some());
    }

    /// For example, OneDrive brings a change from another PC.
    #[test]
    fn the_page_shows_what_another_program_changed() {
        let mut panel = open(with_mine());
        click(&mut panel, "Edit Rain");
        let mut state = with_mine();
        let rain = state.switches.last_mut().unwrap();
        (rain.name, rain.design) = ("Sun".into(), Some([9; 6]));
        hear(&mut panel, state.clone());
        let field = |panel: &Harness<'_, Panel>| {
            let field = panel.get_by_role_and_label(Role::TextInput, "Name");
            field.value().unwrap()
        };
        assert_eq!(field(&panel), "Sun");
        panel.get_by_role_and_label(Role::Slider, "Depth").focus();
        panel.run();
        panel.key_press(Key::ArrowRight);
        panel.run();
        let id = mine("Rain").id;
        let slid = ToEngine::ChangeSound(id.clone(), [10, 9, 9, 9, 9, 9]);
        assert_eq!(changes(&mut panel), [slid]);

        // But news that isn't about it doesn't disturb someone who types a new name.
        panel.get_by_role_and_label(Role::TextInput, "Name").focus();
        panel.run();
        for _ in 0..3 {
            panel.key_press(Key::End);
            panel.key_press(Key::Backspace);
            panel.run();
        }
        assert_eq!(field(&panel), "");
        state.switches.last_mut().unwrap().design = Some([10, 9, 9, 9, 9, 9]);
        state.volume = 20;
        hear(&mut panel, state);
        assert_eq!(field(&panel), "");
        panel.event(Event::Text("My ".into()));
        panel.run();
        let typed = ToEngine::RenameSound(id, "My".into());
        assert_eq!(changes(&mut panel).last(), Some(&typed));
        assert_eq!(field(&panel), "My ");
    }

    /// Its file may be gone. The sliders must not change the sound that plays instead.
    #[test]
    fn the_page_closes_if_its_sound_is_gone() {
        for back in [mine("Cloud").id, "bamboo".into()] {
            let mut panel = open(with_mine());
            click(&mut panel, "Edit Rain");
            let mut state = with_mine();
            state.switches.pop();
            state.switch.clone_from(&back);
            hear(&mut panel, state);
            assert!(panel.query_by_label("New sound").is_some(), "{back}");
            let chosen = panel.state().chosen().unwrap();
            assert_eq!(chosen.id, back);
            assert_ne!(chosen.name, "Rain");
        }
    }

    #[test]
    fn the_page_says_why_nothing_is_heard_or_saved() {
        let open_page = |state: State| {
            let mut panel = open(state);
            click(&mut panel, "Edit Rain");
            panel.hover_at(pos2(1.0, 1.0));
            panel.run();
            panel
        };
        let normal = open_page(with_mine());
        assert!(normal.query_by_label_contains("saves itself").is_some());
        let off = open_page(State {
            on: false,
            ..with_mine()
        });
        assert!(off.query_by_label_contains("is off").is_some());
        let unsaved = open_page(State {
            unsaved: true,
            ..with_mine()
        });
        assert!(unsaved.query_by_label_contains("can't save").is_some());

        let mut normal = normal;
        normal.get_by_role_and_label(Role::Button, "Delete").hover();
        normal.run();
        assert!(normal.query_by_label_contains("Recycle Bin").is_some());
        normal.get_by_role_and_label(Role::Slider, "Depth").hover();
        normal.run();
        assert!(normal.query_by_label("Deep and low").is_some());
    }

    #[test]
    fn all_pages_are_as_high_as_the_switches() {
        for state in [with_mine(), many()] {
            let mut state = state;
            if state.switches.len() > 20 {
                state.switches.push(mine("Rain"));
            }
            let mut panel = open(state);
            let height = panel.state().height;
            scroll_to(&mut panel, "Edit Rain");
            for button in ["Edit Rain", "Back", "Settings", "Back"] {
                click(&mut panel, button);
                assert_eq!(panel.state().height, height, "after {button}");
            }
        }
    }

    #[test]
    fn the_users_sounds_come_first_and_a_long_name_is_cut() {
        let mut state = with_mine();
        let long = "A very long name that never fits in one line of the list";
        state.switches.push(mine(long));
        let panel = open(state);
        let top = |name: &str| {
            let shown = panel.get_by_role_and_label(Role::Button, name);
            shown.rect().top()
        };
        let order = ["New sound", long, "Cloud", "Rain", "Custard", "Bamboo"];
        assert!(order.map(top).is_sorted_by(|a, b| a < b));
    }

    /// People can call a sound anything, also like another one or like a button.
    #[test]
    fn every_row_is_its_own_whatever_its_name_is() {
        let mut state = state();
        let names = ["Rain", "Rain", "New sound", "Settings", "Custard"];
        for (number, name) in names.into_iter().enumerate() {
            let id = format!("{number}.zip");
            state.switches.push(SwitchInfo { id, ..mine(name) });
        }
        let mut panel = open(state);
        for (name, ids) in [
            ("Edit Rain", vec!["0.zip", "1.zip"]),
            ("Rain", vec!["0.zip", "1.zip"]),
            ("Edit New sound", vec!["2.zip"]),
            ("Edit Settings", vec!["3.zip"]),
            ("Custard", vec!["4.zip", "custard"]),
        ] {
            let all = panel.get_all_by_role_and_label(Role::Button, name);
            assert_eq!(all.count(), ids.len(), "{name}");
            for (index, id) in ids.into_iter().enumerate() {
                for scrolls in [true, false] {
                    let mut all = panel.get_all_by_role_and_label(Role::Button, name);
                    let row = all.nth(index).unwrap();
                    if scrolls {
                        row.scroll_to_me();
                    } else {
                        row.click();
                    }
                    drop(all);
                    panel.run_steps(60);
                }
                assert_eq!(changes(&mut panel), [ToEngine::Pick(id.into())]);
                if name.starts_with("Edit") {
                    click(&mut panel, "Back");
                }
            }
        }
    }

    #[test]
    fn a_pack_without_sliders_can_only_be_picked() {
        let mut state = with_mine();
        for switch in &mut state.switches {
            switch.design = None;
        }
        let mut panel = open(state);
        assert!(panel.query_by_label("Edit Rain").is_none());
        click(&mut panel, "Cloud");
        assert_eq!(changes(&mut panel), [ToEngine::Pick(mine("Cloud").id)]);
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
        for _ in 0..8 {
            panel.key_press(Key::Tab);
            panel.run();
            let focused = panel.query_all(By::new().predicate(|node| node.is_focused()));
            seen.extend(focused.filter_map(|node| node.accesskit_node().label()));
        }
        let all = [
            "Settings",
            "Klybbi sounds",
            "New sound",
            "Custard",
            "Bamboo",
            "Pepper",
            "Thunder",
            "Volume",
        ];
        assert_eq!(seen, all);

        for _ in 0..5 {
            panel.key_press(Key::Tab);
            panel.run();
        }
        panel.key_press(Key::Enter);
        panel.run();
        assert_eq!(changes(&mut panel), [ToEngine::Pick("bamboo".into())]);
    }
}
