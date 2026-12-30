//! Finds a switch by its id: the name of a built-in one, or the path of a sound pack zip.
//! Also keeps which switches there are, and which one is chosen.

use crate::builtin;
use anyhow::{Context, Result, ensure};
use klybbi_core::{Category, DESIGN_VERSION, Design, LARGEST_ZIP, Profile, STARTING_POINTS};
use klybbi_link::{Group, SwitchInfo};
use std::path::Path;

pub fn load(id: &str) -> Result<Profile> {
    match builtin::load(id) {
        Some(profile) => profile,
        None => read_pack(Path::new(id)),
    }
}

/// What the panel shows about a switch.
pub fn info(id: &str, profile: &Profile) -> SwitchInfo {
    SwitchInfo {
        id: id.into(),
        name: profile.name.clone(),
        real: real(&profile.description).into(),
        group: profile.category.map_or(Group::Quiet, group),
        yours: builtin::id(id).is_none(),
        design: profile.design.map(Design::values),
    }
}

fn group(category: Category) -> Group {
    match category {
        Category::Creamy => Group::Creamy,
        Category::Thocky => Group::Thocky,
        Category::Clacky => Group::Clacky,
        Category::Clicky => Group::Clicky,
        Category::Quiet => Group::Quiet,
    }
}

/// Built-in switches say what was recorded in the same words. A pack that people made may not.
fn real(description: &str) -> &str {
    let real = description.strip_prefix("Recorded from ");
    real.map_or("", |real| real.trim_end_matches('.'))
}

fn built_in() -> Result<Vec<SwitchInfo>> {
    let switches = builtin::SWITCHES.iter();
    switches.map(|(id, _)| Ok(info(id, &load(id)?))).collect()
}

fn read_pack(path: &Path) -> Result<Profile> {
    let size = std::fs::metadata(path)
        .with_context(|| {
            let names: Vec<_> = builtin::SWITCHES.iter().map(|(name, _)| *name).collect();
            let names = names.join(", ");
            format!("no sound pack here, and no built-in switch has this name. Built in: {names}")
        })?
        .len();
    ensure!(size <= LARGEST_ZIP, "this sound pack is too big");
    let bytes = std::fs::read(path).context("can't open this sound pack")?;
    Ok(Profile::from_zip(&bytes)?)
}

/// The switches that people can choose from.
///
/// A switch is loaded by another thread, so for a moment the chosen one is not the one that
/// sounds. What the user did last always wins.
pub struct Switches {
    all: Vec<SwitchInfo>,
    chosen: String,
    /// The one before it, for when the chosen one is gone.
    previous: String,
    /// The job that loads or makes the switch that the user wants now. What an older job
    /// loads comes too late to be chosen.
    newest: u32,
    /// The chosen one has changes that couldn't be saved.
    unsaved: bool,
    /// The choice of the last time, if it wasn't there when Klybbi started. When Windows
    /// starts, the user's documents may not be ready yet.
    missing: Option<String>,
}

impl Switches {
    /// `profile` is the chosen switch, and `id` its id.
    pub fn new(id: &str, profile: &Profile, missing: Option<String>) -> Result<Self> {
        let mut all = built_in()?;
        if builtin::id(id).is_none() {
            all.push(info(id, profile));
        }
        Ok(Self {
            all,
            chosen: id.into(),
            previous: builtin::FIRST.into(),
            newest: 0,
            unsaved: false,
            missing,
        })
    }

    pub fn all(&self) -> &[SwitchInfo] {
        &self.all
    }

    pub fn chosen_id(&self) -> &str {
        &self.chosen
    }

    /// The switch to start with the next time.
    pub fn last_choice(&self) -> &str {
        self.missing.as_ref().unwrap_or(&self.chosen)
    }

    pub fn chosen(&self) -> Option<&SwitchInfo> {
        self.all.iter().find(|switch| switch.id == self.chosen)
    }

    pub fn is_unsaved(&self) -> bool {
        self.unsaved
    }

    /// The user wants this one, and `job` loads it.
    pub fn pick(&mut self, id: &str, job: u32) {
        self.choose(id);
        self.newest = job;
    }

    /// The user wants a new one, and `job` makes it.
    pub fn make(&mut self, job: u32) {
        self.missing = None;
        self.newest = job;
    }

    fn choose(&mut self, id: &str) {
        self.missing = None;
        if self.chosen != id {
            let before = std::mem::replace(&mut self.chosen, id.into());
            if self.has(&before) {
                self.previous = before;
            }
            self.unsaved = false;
        }
    }

    /// A switch that was picked or made is ready. Returns `true` if the panel must hear about
    /// it, because it is new or another program changed its file.
    pub fn loaded(&mut self, job: u32, info: SwitchInfo) -> bool {
        if job >= self.newest {
            // Nobody picks a new sound. It is chosen because it was made.
            self.choose(&info.id);
        }
        let is_known = self.all.contains(&info);
        self.put(info);
        !is_known
    }

    /// The user moved the sliders of this sound. Returns `true` if it was at most one of them.
    pub fn slid(&mut self, info: SwitchInfo) -> bool {
        let before = self.all.iter().find(|switch| switch.id == info.id);
        let sliders = before.and_then(|before| before.design.zip(info.design));
        self.put(info);
        sliders.is_some_and(|(before, now)| {
            let moved = before
                .iter()
                .zip(now)
                .filter(|(before, now)| *before != now);
            moved.count() <= 1
        })
    }

    fn put(&mut self, info: SwitchInfo) {
        match self.all.iter_mut().find(|switch| switch.id == info.id) {
            Some(known) => *known = info,
            None => self.all.push(info),
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.all.retain(|switch| switch.id != id);
    }

    /// `job` couldn't load its switch, or deleted it. If the user still wants that one, this
    /// chooses another one and returns it. It must be picked.
    pub fn instead_of(&mut self, job: u32) -> Option<String> {
        // After a newer job, its answer is on the way.
        if job < self.newest {
            return None;
        }
        // If this one can't be loaded either, the next one is built in.
        let previous = std::mem::replace(&mut self.previous, builtin::FIRST.into());
        self.chosen = if self.has(&previous) {
            previous
        } else {
            builtin::FIRST.into()
        };
        self.unsaved = false;
        Some(self.chosen.clone())
    }

    /// `yours` is what is in the user's folder now.
    pub fn found(&mut self, mut yours: Vec<SwitchInfo>) {
        // The chosen one still sounds, also if it isn't saved yet or is in another folder.
        if let Some(chosen) = self.chosen().filter(|switch| switch.yours)
            && !yours.iter().any(|switch| switch.id == chosen.id)
        {
            yours.push(chosen.clone());
        }
        self.all.retain(|switch| !switch.yours);
        self.all.extend(yours);
    }

    /// The choice of the last time, if it is here now. It has to be picked.
    pub fn back_again(&self) -> Option<String> {
        self.missing.clone().filter(|id| self.has(id))
    }

    fn has(&self, id: &str) -> bool {
        self.all.iter().any(|switch| switch.id == id)
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        if let Some(switch) = self.all.iter_mut().find(|switch| switch.id == id) {
            switch.name = name.into();
        }
    }

    /// The changes of the sound `before` are saved. If they are in another file, that is its
    /// id now. Returns `true` if the panel must hear about it.
    pub fn saved(&mut self, before: &str, now: &str) -> bool {
        let ids = self.all.iter_mut().map(|switch| &mut switch.id);
        for id in ids.chain([&mut self.chosen, &mut self.previous]) {
            if id == before {
                *id = now.into();
            }
        }
        let was_unsaved = self.chosen == now && std::mem::replace(&mut self.unsaved, false);
        was_unsaved || before != now
    }

    /// Returns `true` if the panel must hear about it.
    pub fn not_saved(&mut self, id: &str) -> bool {
        self.chosen == id && !std::mem::replace(&mut self.unsaved, true)
    }

    /// A new sound starts like the chosen one: with the same sliders, or those that come
    /// closest to a recording.
    pub fn first_design(&self) -> Design {
        let chosen = self.chosen();
        let same = chosen.and_then(|switch| design(switch.design?));
        let mut starts = STARTING_POINTS.into_iter();
        let near = starts
            .find(|(category, _)| chosen.is_some_and(|switch| switch.group == group(*category)));
        same.unwrap_or(near.unwrap_or(STARTING_POINTS[0]).1)
    }
}

/// `None` if a slider is above 100.
pub fn design(sliders: [u8; 6]) -> Option<Design> {
    Design::new(DESIGN_VERSION, sliders.map(u32::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn switches(missing: Option<&str>) -> Switches {
        let id = builtin::FIRST;
        Switches::new(id, &load(id).unwrap(), missing.map(Into::into)).unwrap()
    }

    fn mine(id: &str, design: [u8; 6]) -> SwitchInfo {
        SwitchInfo {
            id: id.into(),
            name: id.trim_end_matches(".zip").into(),
            real: String::new(),
            group: Group::Thocky,
            yours: true,
            design: Some(design),
        }
    }

    fn yours(switches: &Switches) -> Vec<&str> {
        let yours = switches.all().iter().filter(|switch| switch.yours);
        yours.map(|switch| switch.id.as_str()).collect()
    }

    #[test]
    fn a_new_sound_is_chosen_and_one_slider_is_a_small_change() {
        let mut switches = switches(None);
        switches.make(1);
        assert!(switches.loaded(1, mine("a.zip", [5; 6])), "it is new");
        assert_eq!(switches.chosen_id(), "a.zip");
        assert!(switches.slid(mine("a.zip", [5, 5, 5, 5, 5, 9])));
        assert!(!switches.slid(mine("a.zip", [7; 6])));
        assert_eq!(switches.first_design().values(), [7; 6]);

        switches.pick("a.zip", 2);
        switches.pick("a.zip", 3);
        let other = mine("a.zip", [7, 7, 7, 7, 7, 8]);
        assert!(switches.loaded(2, other.clone()), "someone changed it");
        assert!(!switches.loaded(3, other));
        assert_eq!(yours(&switches), ["a.zip"]);
    }

    #[test]
    fn what_the_user_did_last_wins() {
        let bamboo = || info("bamboo", &load("bamboo").unwrap());
        let mut switches = switches(None);
        switches.make(1);
        switches.loaded(1, mine("a.zip", [5; 6]));
        switches.pick("bamboo", 3);
        // The sliders moved just before it was picked.
        switches.slid(mine("a.zip", [6; 6]));
        assert_eq!(switches.chosen_id(), "bamboo");
        assert!(!switches.loaded(3, bamboo()));
        assert_eq!(switches.chosen_id(), "bamboo");
        assert_eq!(switches.last_choice(), "bamboo");

        // The user made a sound, but picked the same switch again before it was ready.
        switches.pick("bamboo", 4);
        switches.make(5);
        switches.pick("bamboo", 6);
        switches.loaded(4, bamboo());
        assert!(switches.loaded(5, mine("b.zip", [5; 6])));
        assert_eq!(switches.chosen_id(), "bamboo");
        switches.loaded(6, bamboo());
        assert_eq!(switches.chosen_id(), "bamboo");
        assert_eq!(yours(&switches), ["a.zip", "b.zip"]);
    }

    #[test]
    fn without_the_chosen_one_it_goes_back_to_the_one_before() {
        let mut switches = switches(None);
        switches.pick("bamboo", 1);
        switches.make(2);
        switches.loaded(2, mine("a.zip", [5; 6]));
        assert_eq!(gone(&mut switches, 3, "a.zip").as_deref(), Some("bamboo"));
        switches.pick("bamboo", 4);
        assert!(yours(&switches).is_empty());

        // The one before it is gone too.
        switches.make(5);
        switches.loaded(5, mine("b.zip", [1; 6]));
        switches.make(6);
        switches.loaded(6, mine("c.zip", [2; 6]));
        switches.found(vec![mine("c.zip", [2; 6])]);
        let back = gone(&mut switches, 7, "c.zip");
        assert_eq!(back.as_deref(), Some(builtin::FIRST));
    }

    #[test]
    fn it_does_not_go_back_and_forth_between_two_that_are_busy() {
        let mut switches = switches(None);
        switches.found(vec![mine("a.zip", [1; 6]), mine("b.zip", [2; 6])]);
        switches.pick("a.zip", 1);
        switches.pick("b.zip", 2);
        for (job, back) in [(2, "a.zip"), (3, builtin::FIRST)] {
            assert_eq!(switches.instead_of(job).as_deref(), Some(back));
            switches.pick(back, job + 1);
            assert_eq!(switches.chosen_id(), back);
        }
        assert_eq!(yours(&switches), ["a.zip", "b.zip"]);
    }

    #[test]
    fn one_that_moved_to_another_file_and_is_gone_is_not_chosen() {
        let mut switches = switches(None);
        switches.found(vec![mine("a.zip", [1; 6])]);
        switches.pick("a.zip", 1);
        // The user deletes it and picks it again, before Klybbi could save its last change.
        switches.pick("a.zip", 3);
        switches.saved("a.zip", "a 2.zip");
        assert_eq!(gone(&mut switches, 2, "a 2.zip"), None);
        let back = gone(&mut switches, 3, "a.zip");
        assert_eq!(back.as_deref(), Some(builtin::FIRST));
        assert!(switches.chosen().is_some());
    }

    fn gone(switches: &mut Switches, job: u32, id: &str) -> Option<String> {
        switches.remove(id);
        switches.instead_of(job)
    }

    #[test]
    fn a_new_sound_wins_from_the_one_before_a_deleted_one() {
        let mut switches = switches(None);
        switches.pick("bamboo", 1);
        switches.make(2);
        switches.loaded(2, mine("a.zip", [5; 6]));
        // The user deletes it, and makes another one before that is done.
        switches.make(4);
        assert_eq!(gone(&mut switches, 3, "a.zip"), None);
        assert!(switches.loaded(4, mine("b.zip", [5; 6])));
        assert_eq!(switches.chosen_id(), "b.zip");
        assert_eq!(gone(&mut switches, 5, "b.zip").as_deref(), Some("bamboo"));
    }

    #[test]
    fn the_folder_is_shown_as_it_is_but_the_chosen_sound_stays() {
        let mut switches = switches(None);
        switches.found(vec![mine("b.zip", [1; 6]), mine("a.zip", [1; 6])]);
        assert_eq!(yours(&switches), ["b.zip", "a.zip"]);
        switches.pick("b.zip", 1);
        switches.loaded(1, mine("b.zip", [1; 6]));
        switches.found(vec![]);
        assert_eq!(yours(&switches), ["b.zip"]);
        switches.found(vec![mine("b.zip", [2; 6])]);
        assert_eq!(yours(&switches), ["b.zip"]);
        assert_eq!(switches.chosen().unwrap().design, Some([2; 6]));
        let built_in = switches.all().iter().filter(|switch| !switch.yours);
        assert_eq!(built_in.count(), builtin::SWITCHES.len());
    }

    #[test]
    fn in_another_file_it_is_still_the_same_sound() {
        let mut switches = switches(None);
        switches.loaded(1, mine("a.zip", [5; 6]));
        assert!(!switches.saved("a.zip", "a.zip"));
        switches.rename("a.zip", "Rain");
        assert!(switches.saved("a.zip", "b.zip"));
        assert_eq!(switches.chosen().unwrap().name, "Rain");
        assert_eq!(switches.chosen_id(), "b.zip");
        assert_eq!(yours(&switches), ["b.zip"]);

        // It is saved just before another one is picked.
        switches.pick("bamboo", 2);
        assert!(switches.saved("b.zip", "c.zip"));
        switches.loaded(2, info("bamboo", &load("bamboo").unwrap()));
        assert_eq!(switches.instead_of(2).as_deref(), Some("c.zip"));
    }

    #[test]
    fn only_the_chosen_sound_can_be_unsaved() {
        let mut switches = switches(None);
        switches.loaded(1, mine("a.zip", [5; 6]));
        assert!(switches.not_saved("a.zip"));
        assert!(!switches.not_saved("a.zip"), "the panel knows it");
        assert!(switches.is_unsaved());
        assert!(switches.saved("a.zip", "a.zip"));
        assert!(!switches.is_unsaved());

        switches.not_saved("a.zip");
        switches.pick("bamboo", 2);
        assert!(!switches.is_unsaved());
        assert!(!switches.not_saved("a.zip"));
        assert!(!switches.is_unsaved());
    }

    /// When Windows starts, the documents may come later than Klybbi.
    #[test]
    fn a_sound_that_comes_later_is_chosen_again() {
        let mut later = switches(Some("a.zip"));
        assert_eq!(later.last_choice(), "a.zip", "it isn't forgotten");
        later.found(vec![]);
        assert_eq!(later.back_again(), None);
        later.found(vec![mine("a.zip", [5; 6])]);
        assert_eq!(later.back_again().as_deref(), Some("a.zip"));
        later.pick("a.zip", 1);
        assert_eq!(later.back_again(), None);

        // But not if the user picked something in between, also if it plays already, or if a
        // new sound is on its way.
        let mut picked = switches(Some("a.zip"));
        picked.pick(builtin::FIRST, 1);
        let mut made = switches(Some("a.zip"));
        made.make(1);
        for mut switches in [picked, made] {
            switches.found(vec![mine("a.zip", [5; 6])]);
            assert_eq!(switches.back_again(), None);
            assert_eq!(switches.last_choice(), builtin::FIRST);
        }
    }

    #[test]
    fn a_new_sound_starts_like_the_chosen_switch() {
        let mut switches = switches(None);
        for (id, category) in [("thunder", Category::Clicky), ("plum", Category::Thocky)] {
            switches.pick(id, 1);
            let near = STARTING_POINTS.iter().find(|(start, _)| *start == category);
            assert_eq!(switches.first_design(), near.unwrap().1, "{id}");
        }
        assert!(design([100; 6]).is_some() && design([101; 6]).is_none());
    }

    #[test]
    fn every_built_in_switch_can_be_shown() {
        let switches = built_in().unwrap();
        assert_eq!(switches.len(), builtin::SWITCHES.len());
        let bamboo = switches
            .iter()
            .find(|switch| switch.id == "bamboo")
            .unwrap();
        assert_eq!(
            (bamboo.name.as_str(), bamboo.group),
            ("Bamboo", Group::Thocky)
        );
        assert_eq!(bamboo.real, "Holy Panda");
        assert!(!bamboo.yours && bamboo.design.is_none());
        assert!(switches.iter().all(|switch| !switch.real.is_empty()));
    }

    #[test]
    fn a_wrong_name_says_which_ones_exist() {
        let error = load("tunder").err().unwrap().to_string();
        assert!(error.contains("thunder"), "{error}");
    }
}
