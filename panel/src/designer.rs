//! The page with the sliders, for a sound that the user makes. It has no Save button: the
//! engine hears every change, plays it and saves it.

use crate::theme::{SMALL, regular};
use crate::widgets::{PAD, back, colors, name_field, row, slider, text, tile, word};
use eframe::egui::{Align2, Key, Modifiers, Rect, Response, Ui, pos2, vec2};
use klybbi_core::{Category, DESIGN_VERSION, Design, SURPRISE};
use klybbi_link::{Group, LONGEST_NAME, SwitchInfo, ToEngine, tidy};
use std::hash::{BuildHasher, RandomState};

/// The six sliders, from 0 to 100.
pub type Values = [u8; 6];

/// The name of each slider, and what its two ends mean. The website says the same.
const SLIDERS: [[&str; 3]; 6] = [
    ["Depth", "Light and high", "Deep and low"],
    ["Click", "Smooth", "Sharp click"],
    ["Body", "Solid", "Hollow case"],
    ["Spring", "None", "Metallic ping"],
    ["Length", "Short and tight", "Long and soft"],
    ["Softness", "Hard plastic", "Cushioned"],
];

pub const HEADER: f32 = 32.0;
const SLIDER: f32 = 35.0;
/// Where the lines of the sliders start, after their names.
const LINES: f32 = 78.0;
const HINT: f32 = 30.0;
const BUTTONS: f32 = 28.0;
/// Between the edge and the words above and below the box, in line with those inside it.
const INSIDE: f32 = PAD + 10.0;

const TYPE: &str = "Type to hear it. It saves itself.";
const NO_SOUND: &str = "Sound is off, so you hear nothing.";
const UNSAVED: &str = "Klybbi can't save it in Documents.";
const DELETE: &str = "It goes to the Recycle Bin.";

pub struct Designer {
    /// What is in the field, so it may be empty for a moment.
    typed: String,
    /// The name before the user started to type.
    before: String,
    steps: Steps,
}

impl Designer {
    pub fn new(name: &str, values: Values) -> Self {
        Self {
            typed: name.into(),
            before: name.into(),
            steps: Steps::new(values),
        }
    }

    /// Without a new name, it keeps the one that it had.
    pub fn name(&self) -> String {
        tidy(&self.typed).unwrap_or_else(|| self.before.clone())
    }

    pub fn values(&self) -> Values {
        self.steps.values
    }

    /// If this switch has the same name and the same sliders as the page.
    pub fn shows(&self, switch: &SwitchInfo) -> bool {
        // In a pack of someone else, the name may not be tidy.
        let is_named = tidy(&switch.name).is_none_or(|name| name == self.name());
        is_named && switch.design == Some(self.values())
    }

    /// How it sounds, for the color.
    pub fn group(&self) -> Group {
        let design = Design::new(DESIGN_VERSION, self.values().map(u32::from));
        match design.map(Design::category) {
            Some(Category::Creamy) => Group::Creamy,
            Some(Category::Thocky) => Group::Thocky,
            Some(Category::Clacky) => Group::Clacky,
            Some(Category::Clicky) => Group::Clicky,
            Some(Category::Quiet) | None => Group::Quiet,
        }
    }

    /// Draws the page for the sound with this id. `false` means that the user leaves it.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        id: &str,
        sounding: bool,
        unsaved: bool,
        changes: &mut Vec<ToEngine>,
    ) -> bool {
        let place = row(ui, HEADER);
        let arrow = place.with_max_x(place.left() + HEADER);
        let goes_back = back(ui, arrow, "").clicked();
        let field = Rect::from_min_max(arrow.right_top(), place.right_bottom());
        let field = field.shrink2(vec2(0.0, 1.0));
        let field = name_field(ui, field, "Name", LONGEST_NAME, &mut self.typed);
        if field.changed() {
            changes.push(ToEngine::RenameSound(id.into(), self.name()));
        }
        if field.lost_focus() {
            self.before = self.name();
            self.typed.clone_from(&self.before);
        }
        ui.add_space(6.0);

        let before = self.values();
        let ends = self.sliders(ui, sounding);
        let line = row(ui, HINT).shrink2(vec2(INSIDE, 0.0));
        let delete = self.buttons(ui, field.has_focus());
        let hint = if unsaved {
            Hint::Problem(UNSAVED)
        } else if delete.hovered() || delete.has_focus() {
            Hint::Words(DELETE)
        } else if let Some(ends) = ends {
            Hint::Ends(ends)
        } else if sounding {
            Hint::Words(TYPE)
        } else {
            Hint::Words(NO_SOUND)
        };
        hint.show(ui, line);
        if self.values() != before {
            changes.push(ToEngine::ChangeSound(id.into(), self.values()));
        }
        if delete.clicked() {
            changes.push(ToEngine::DeleteSound(id.into()));
        }
        !goes_back && !delete.clicked()
    }

    /// Returns what the ends of the slider mean that the user looks at.
    fn sliders(&mut self, ui: &mut Ui, sounding: bool) -> Option<[&'static str; 2]> {
        let place = row(ui, SLIDER * SLIDERS.len() as f32 + 2.0 * PAD);
        tile(ui, place);
        let group = if sounding { self.group() } else { Group::Quiet };
        let color = colors(ui).group(group);
        let mut ends = None;
        for (index, [name, low, high]) in SLIDERS.into_iter().enumerate() {
            let top = place.top() + PAD + SLIDER * index as f32;
            let line = Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), SLIDER));
            let here = ui.rect_contains_pointer(line);
            let rail = Rect::from_min_max(
                pos2(line.left() + LINES, line.top()),
                pos2(line.right() - INSIDE, line.bottom()),
            );
            let mut value = self.values()[index];
            let shown = slider(ui, rail, name, &mut value, color);
            if value != self.values()[index] {
                let now = ui.input(|input| input.time);
                self.steps.slide(index, value, now);
            }
            let busy = shown.dragged() || shown.has_focus();
            if busy || (here && ends.is_none()) {
                ends = Some([low, high]);
            }
            let words = if busy || here {
                colors(ui).text
            } else {
                colors(ui).quiet
            };
            let at = pos2(line.left() + INSIDE, line.center().y);
            ui.painter()
                .text(at, Align2::LEFT_CENTER, name, regular(SMALL + 1.0), words);
        }
        ends
    }

    /// Returns the button "Delete".
    fn buttons(&mut self, ui: &mut Ui, writing: bool) -> Response {
        let place = row(ui, BUTTONS).shrink2(vec2(INSIDE - 8.0, 0.0));
        let surprise = word(ui, place, Align2::LEFT_CENTER, "Surprise me", true);
        if surprise.clicked() {
            self.steps.set(surprise_me());
        }
        let rest = place.with_min_x(surprise.rect.right() + 4.0);
        let undo = word(ui, rest, Align2::LEFT_CENTER, "Undo", self.steps.can_undo());
        // In the name, these keys belong to the text.
        let pressed =
            |modifiers, key| !writing && ui.input_mut(|input| input.consume_key(modifiers, key));
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        if pressed(Modifiers::COMMAND, Key::Y) || pressed(shift, Key::Z) {
            self.steps.redo();
        } else if undo.clicked() || pressed(Modifiers::COMMAND, Key::Z) {
            self.steps.undo();
        }
        word(ui, rest, Align2::RIGHT_CENTER, "Delete", true)
    }
}

/// The line below the sliders.
enum Hint {
    /// What the two ends of a slider mean.
    Ends([&'static str; 2]),
    Words(&'static str),
    Problem(&'static str),
}

impl Hint {
    fn show(self, ui: &mut Ui, place: Rect) {
        let colors = colors(ui);
        let mut write = |align, words, color| {
            text(ui, place, align, words, regular(SMALL), color);
        };
        match self {
            Self::Ends([low, high]) => {
                write(Align2::LEFT_CENTER, low, colors.quiet);
                write(Align2::RIGHT_CENTER, high, colors.quiet);
            }
            Self::Words(words) => write(Align2::LEFT_CENTER, words, colors.quiet),
            Self::Problem(words) => write(Align2::LEFT_CENTER, words, colors.text),
        }
    }
}

/// Random sliders that still sound good.
fn surprise_me() -> Values {
    SURPRISE.map(|(low, high)| {
        // Each `RandomState` is different, and Windows picks the first one.
        let number = RandomState::new().hash_one(low);
        low + (number % u64::from(high - low + 1)) as u8
    })
}

/// The sliders with undo and redo, as on the website.
struct Steps {
    values: Values,
    past: Vec<Values>,
    future: Vec<Values>,
    /// The slider that moved last, and when.
    last: Option<(usize, f64)>,
}

impl Steps {
    const MOST: usize = 200;
    /// Moves of the same slider with shorter pauses than this are one step, in seconds.
    const SAME_MOVE: f64 = 0.7;

    fn new(values: Values) -> Self {
        Self {
            values,
            past: Vec::new(),
            future: Vec::new(),
            last: None,
        }
    }

    /// `time` is in seconds.
    fn slide(&mut self, slider: usize, value: u8, time: f64) {
        let goes_on = self
            .last
            .is_some_and(|(last, at)| last == slider && time - at < Self::SAME_MOVE);
        let mut values = self.values;
        values[slider] = value;
        if goes_on {
            self.values = values;
        } else {
            self.set(values);
        }
        self.last = Some((slider, time));
    }

    /// All sliders at once.
    fn set(&mut self, values: Values) {
        self.last = None;
        if values == self.values {
            return;
        }
        if self.past.len() == Self::MOST {
            self.past.remove(0);
        }
        self.past.push(self.values);
        self.future.clear();
        self.values = values;
    }

    fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    fn undo(&mut self) {
        if let Some(before) = self.past.pop() {
            self.last = None;
            self.future
                .push(std::mem::replace(&mut self.values, before));
        }
    }

    fn redo(&mut self) {
        if let Some(after) = self.future.pop() {
            self.last = None;
            self.past.push(std::mem::replace(&mut self.values, after));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_is_one_step_and_a_pause_starts_the_next() {
        let mut steps = Steps::new([50; 6]);
        assert!(!steps.can_undo());
        for (value, time) in [(51, 1.0), (60, 1.1), (70, 1.7)] {
            steps.slide(2, value, time);
        }
        steps.slide(2, 80, 5.0);
        steps.slide(3, 10, 5.1);
        assert_eq!(steps.values, [50, 50, 80, 10, 50, 50]);
        let mut seen = Vec::new();
        while steps.can_undo() {
            steps.undo();
            seen.push((steps.values[2], steps.values[3]));
        }
        assert_eq!(seen, [(80, 50), (70, 50), (50, 50)]);
        for _ in 0..5 {
            steps.redo();
        }
        assert_eq!(steps.values, [50, 50, 80, 10, 50, 50]);
    }

    #[test]
    fn a_change_after_undo_forgets_what_was_undone() {
        let mut steps = Steps::new([1; 6]);
        steps.set([2; 6]);
        steps.set([2; 6]);
        steps.undo();
        assert!(!steps.can_undo(), "the same sliders are no step");
        steps.set([3; 6]);
        steps.redo();
        assert_eq!(steps.values, [3; 6]);
        for step in 0..250 {
            steps.set([step % 100; 6]);
        }
        assert_eq!(steps.past.len(), Steps::MOST);
    }

    #[test]
    fn surprises_stay_in_their_range_and_differ() {
        let all: Vec<_> = (0..200).map(|_| surprise_me()).collect();
        for values in &all {
            for (value, (low, high)) in values.iter().zip(SURPRISE) {
                assert!((low..=high).contains(value), "{values:?}");
            }
        }
        for slider in 0..6 {
            let mut values: Vec<_> = all.iter().map(|values| values[slider]).collect();
            values.sort_unstable();
            values.dedup();
            assert!(values.len() > 15, "slider {slider}: {values:?}");
        }
    }
}
