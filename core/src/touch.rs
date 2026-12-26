use crate::{KeyKind, Motion, Switch};
use std::ops::Range;
use std::sync::Arc;

/// How much the pitch and volume of each press differ, up or down.
const PITCH_CHANGE: f32 = 0.03;
const VOLUME_CHANGE: f32 = 0.10;

const MS: f32 = 1_000_000.0;

/// Volume by the time since the last press: fast typing is lighter, and the first
/// key after a pause is stronger. In between, it changes smoothly.
const STRENGTH: [(f32, f32); 3] = [(80.0 * MS, 0.8), (300.0 * MS, 1.0), (1_000.0 * MS, 1.12)];

/// One sound to play, and how.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Which recording of the switch.
    pub sound: usize,
    /// 1.0 is the recorded pitch. Higher is faster and higher.
    pub speed: f32,
    pub volume: f32,
}

/// Makes typing sound natural, so no two presses are exactly the same.
pub struct Touch {
    switch: Arc<Switch>,
    random: u64,
    last_press: Option<u64>,
    strength: f32,
    last_sound: usize,
}

impl Touch {
    pub fn new(switch: Arc<Switch>, seed: u64) -> Self {
        Self {
            switch,
            random: seed,
            last_press: None,
            strength: 1.0,
            last_sound: usize::MAX,
        }
    }

    /// `time` is in nanoseconds. `None` if the switch has no sound for this movement.
    pub fn hit(&mut self, kind: KeyKind, motion: Motion, time: u64) -> Option<Hit> {
        if motion == Motion::Down {
            let pause = self.last_press.map(|last| time.saturating_sub(last));
            self.last_press = Some(time);
            self.strength = strength(pause);
        }
        let sound = self.pick(self.switch.recordings(kind, motion))?;
        Some(Hit {
            sound,
            speed: 1.0 + PITCH_CHANGE * self.random(),
            volume: self.strength * (1.0 + VOLUME_CHANGE * self.random()),
        })
    }

    /// Never the same recording twice in a row, if there is another one.
    fn pick(&mut self, recordings: Range<usize>) -> Option<usize> {
        let repeats = recordings.len() > 1 && recordings.contains(&self.last_sound);
        let choices = recordings.len() - usize::from(repeats);
        if choices == 0 {
            return None;
        }
        let mut sound = recordings.start + (self.next_random() % choices as u64) as usize;
        if repeats && sound >= self.last_sound {
            sound += 1;
        }
        self.last_sound = sound;
        Some(sound)
    }

    /// From -1 to 1.
    fn random(&mut self) -> f32 {
        (self.next_random() >> 40) as f32 / (1_u32 << 23) as f32 - 1.0
    }

    /// SplitMix64, a small and fast random number generator.
    fn next_random(&mut self) -> u64 {
        self.random = self.random.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.random;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }
}

fn strength(pause: Option<u64>) -> f32 {
    let [(fast, light), (normal, middle), (slow, strong)] = STRENGTH;
    let Some(pause) = pause else {
        return strong;
    };
    let pause = pause as f32;
    let between = |from: f32, to: f32, low: f32, high: f32| {
        low + (high - low) * ((pause - from) / (to - from)).clamp(0.0, 1.0)
    };
    if pause < normal {
        between(fast, normal, light, middle)
    } else {
        between(normal, slow, middle, strong)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sound;

    fn touch() -> Touch {
        let sounds = |count| vec![Sound::from_samples(vec![0.5]); count];
        let mut switch = Switch::default();
        switch.add(KeyKind::Normal, Motion::Down, sounds(5));
        switch.add(KeyKind::Normal, Motion::Up, sounds(1));
        Touch::new(Arc::new(switch), 7)
    }

    #[test]
    fn uses_every_recording_but_never_twice_in_a_row() {
        let mut touch = touch();
        let mut used = [0; 5];
        let mut last = usize::MAX;
        for time in 0..1_000 {
            let hit = touch.hit(KeyKind::Normal, Motion::Down, time).unwrap();
            assert_ne!(hit.sound, last);
            last = hit.sound;
            used[hit.sound] += 1;
        }
        assert!(used.iter().all(|count| *count > 120), "{used:?}");
    }

    #[test]
    fn changes_stay_small_and_even() {
        let mut touch = touch();
        let hits: Vec<Hit> = (0..2_000)
            .filter_map(|_| touch.hit(KeyKind::Normal, Motion::Up, 0))
            .collect();
        assert_eq!(hits.len(), 2_000);
        for hit in &hits {
            assert!((0.97..=1.03).contains(&hit.speed));
            assert!((0.9..=1.1).contains(&hit.volume));
        }
        let average = hits.iter().map(|hit| hit.speed).sum::<f32>() / hits.len() as f32;
        assert!((average - 1.0).abs() < 0.002);
    }

    #[test]
    fn fast_typing_is_lighter_and_a_pause_makes_it_stronger() {
        let after_ms = |ms: u64| strength(Some(ms * 1_000_000));
        assert_eq!(after_ms(20), 0.8);
        assert!(after_ms(120) < after_ms(200));
        assert!((after_ms(300) - 1.0).abs() < 1e-6);
        assert!((after_ms(60_000) - 1.12).abs() < 1e-6);
        assert_eq!(strength(None), after_ms(60_000));
    }

    #[test]
    fn a_switch_without_sounds_stays_silent() {
        let mut touch = Touch::new(Arc::new(Switch::default()), 1);
        assert_eq!(touch.hit(KeyKind::Space, Motion::Down, 0), None);
    }
}
