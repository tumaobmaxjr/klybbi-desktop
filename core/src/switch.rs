use crate::{Key, Sound};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Down,
    Up,
}

/// What to play when a key moves.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// Which recordings to choose from. Empty means silent.
    pub sounds: Vec<usize>,
    /// 1.0 is normal.
    pub volume: f32,
    pub speed: f32,
}

/// How much each press differs, up or down. 0.1 is 10%.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Variation {
    pub speed: f32,
    pub volume: f32,
}

/// All sounds of one switch, loaded into memory and ready to play.
#[derive(Debug, PartialEq)]
pub struct Switch {
    pub(crate) sounds: Vec<Sound>,
    /// Down and up for each key, by `Key::index`.
    pub(crate) keys: Vec<[Choice; 2]>,
    /// For keys that aren't in our list.
    pub(crate) unknown: [Choice; 2],
    pub(crate) variation: Variation,
}

impl Switch {
    /// Every key plays something, also one that we don't know.
    pub fn choice(&self, key: Option<Key>, motion: Motion) -> &Choice {
        let choices = key
            .and_then(|key| self.keys.get(key.index()))
            .unwrap_or(&self.unknown);
        let [down, up] = choices;
        match motion {
            Motion::Down => down,
            Motion::Up => up,
        }
    }

    pub fn sounds(&self) -> &[Sound] {
        &self.sounds
    }

    pub fn variation(&self) -> Variation {
        self.variation
    }

    /// One group of recordings for every key, for tests.
    #[cfg(test)]
    pub(crate) fn simple(down: Vec<Sound>, up: Vec<Sound>) -> Self {
        let choice = |sounds: std::ops::Range<usize>| Choice {
            sounds: sounds.collect(),
            volume: 1.0,
            speed: 1.0,
        };
        let middle = down.len();
        let sounds: Vec<Sound> = down.into_iter().chain(up).collect();
        Self {
            keys: Vec::new(),
            unknown: [choice(0..middle), choice(middle..sounds.len())],
            sounds,
            variation: Variation {
                speed: 0.03,
                volume: 0.1,
            },
        }
    }
}
