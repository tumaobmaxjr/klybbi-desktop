use crate::Sound;
use std::ops::Range;

/// Keys that sound different from the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Normal,
    Space,
    Enter,
    Backspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Down,
    Up,
}

/// All recordings of one switch, loaded into memory.
#[derive(Debug, Default)]
pub struct Switch {
    sounds: Vec<Sound>,
    groups: Vec<(KeyKind, Motion, Range<usize>)>,
}

impl Switch {
    /// Adds recordings of the same movement. One of them is picked for each press.
    pub fn add(&mut self, kind: KeyKind, motion: Motion, sounds: impl IntoIterator<Item = Sound>) {
        let start = self.sounds.len();
        self.sounds.extend(sounds);
        self.groups.push((kind, motion, start..self.sounds.len()));
    }

    /// The recordings to choose from. A key without its own sounds like a normal key.
    pub fn recordings(&self, kind: KeyKind, motion: Motion) -> Range<usize> {
        let find = |kind| {
            self.groups
                .iter()
                .find(|(k, m, range)| *k == kind && *m == motion && !range.is_empty())
        };
        find(kind)
            .or_else(|| find(KeyKind::Normal))
            .map_or(0..0, |(_, _, range)| range.clone())
    }

    pub fn sounds(&self) -> &[Sound] {
        &self.sounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_without_their_own_sound_use_the_normal_one() {
        let sound = || Sound::from_samples(vec![0.5]);
        let mut switch = Switch::default();
        switch.add(KeyKind::Normal, Motion::Down, [sound(), sound()]);
        switch.add(KeyKind::Space, Motion::Down, [sound()]);
        switch.add(KeyKind::Enter, Motion::Down, []);
        assert_eq!(switch.recordings(KeyKind::Normal, Motion::Down), 0..2);
        assert_eq!(switch.recordings(KeyKind::Space, Motion::Down), 2..3);
        assert_eq!(switch.recordings(KeyKind::Enter, Motion::Down), 0..2);
        assert!(switch.recordings(KeyKind::Space, Motion::Up).is_empty());
    }
}
