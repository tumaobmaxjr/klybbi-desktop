use crate::{Key, Motion, Switch};
use std::sync::Arc;

const MS: f32 = 1_000_000.0;

/// A line through points of time and decibels.
type Curve = [(f32, f32); 5];

/// By the time since the last press: fast typing is lighter, and the first key after a
/// pause is stronger.
const PRESS: Curve = [
    (50.0, -4.5),
    (100.0, -2.8),
    (180.0, -1.2),
    (350.0, 0.3),
    (1_000.0, 1.5),
];

/// By how long the key was down: a quick tap also comes up softly.
const RELEASE: Curve = [
    (40.0, -3.5),
    (90.0, -1.5),
    (160.0, 0.0),
    (300.0, 0.5),
    (1_000.0, 0.5),
];

/// How much softer each finger is than the index finger and the thumb, in decibels, with
/// the keys that it normally presses.
const FINGERS: [(f32, &[&str]); 3] = [
    // Little fingers.
    (
        -2.2,
        &[
            "Backquote",
            "Digit1",
            "KeyQ",
            "KeyA",
            "KeyZ",
            "Tab",
            "CapsLock",
            "ShiftLeft",
            "ControlLeft",
            "Digit0",
            "KeyP",
            "Semicolon",
            "Slash",
            "Minus",
            "Equal",
            "BracketLeft",
            "BracketRight",
            "Backslash",
            "Quote",
            "ShiftRight",
            "ControlRight",
            "NumpadEnter",
        ],
    ),
    // Ring fingers.
    (
        -1.2,
        &[
            "Digit2", "KeyW", "KeyS", "KeyX", "Digit9", "KeyO", "KeyL", "Period", "Numpad3",
            "Numpad6", "Numpad9",
        ],
    ),
    // Middle fingers.
    (
        -0.3,
        &[
            "Digit3", "KeyE", "KeyD", "KeyC", "Digit8", "KeyI", "KeyK", "Comma", "Numpad2",
            "Numpad5", "Numpad8",
        ],
    ),
];

/// Above this tone, a normal press gets quieter. A softer press is duller too.
const NORMAL_TONE_HZ: f32 = 14_000.0;

/// How much the pitch changes, up or down, when a recording plays twice in a row.
const REPEATED_PITCH: f32 = 0.03;

/// One sound to play, and how.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Which recording of the switch.
    pub sound: usize,
    /// 1.0 is the recorded pitch. Higher is faster and higher.
    pub speed: f32,
    pub volume: f32,
    /// 1.0 is as bright as the recording. Lower is duller.
    pub tone: f32,
}

/// Makes typing sound like real fingers, so no two presses are exactly the same.
pub struct Touch {
    switch: Arc<Switch>,
    random: u64,
    last_press: Option<u64>,
    /// The hand slowly gets heavier and lighter, in decibels.
    mood: f32,
    /// The last press and the last release.
    last_sounds: [usize; 2],
    /// For each key, by `Key::index`, and last for keys that we don't know.
    keys: Box<[Finger]>,
}

/// What a finger does on one key, in decibels.
#[derive(Clone, Copy, Default)]
struct Finger {
    strength: f32,
    /// When it went down, and how hard. Forgotten when it comes up.
    pressed: (u64, f32),
}

impl Touch {
    pub fn new(switch: Arc<Switch>, seed: u64) -> Self {
        let mut keys = vec![Finger::default(); Key::all().count() + 1];
        for (strength, names) in FINGERS {
            for key in names.iter().filter_map(|name| Key::from_name(name)) {
                keys[key.index()].strength = strength;
            }
        }
        Self {
            switch,
            random: seed,
            last_press: None,
            mood: 0.0,
            last_sounds: [usize::MAX; 2],
            keys: keys.into(),
        }
    }

    /// Uses another switch from the next key on.
    pub fn change_switch(&mut self, switch: Arc<Switch>) {
        self.switch = switch;
        self.last_sounds = [usize::MAX; 2];
    }

    /// `time` is in nanoseconds, and `key` is `None` for a key we don't know.
    ///
    /// Returns `None` if this movement is silent.
    pub fn hit(&mut self, key: Option<Key>, motion: Motion, time: u64) -> Option<Hit> {
        let strength = match motion {
            Motion::Down => self.press(key, time),
            Motion::Up => self.release(key, time),
        };
        let switch = Arc::clone(&self.switch);
        let choice = switch.choice(key, motion);
        if choice.volume == 0.0 {
            return None;
        }
        let last = self.last_sounds[motion as usize];
        let sound = self.pick(&choice.sounds, last)?;
        self.last_sounds[motion as usize] = sound;
        let variation = switch.variation();
        // The same key again and again, such as Backspace, may have only one recording.
        let pitch = if sound == last && variation.speed > 0.0 {
            variation.speed.max(REPEATED_PITCH)
        } else {
            variation.speed
        };
        Some(Hit {
            sound,
            speed: choice.speed * (1.0 + pitch * self.random()),
            volume: choice.volume * gain(strength) * (1.0 + variation.volume * self.random()),
            tone: tone(strength),
        })
    }

    /// How hard a key goes down, in decibels.
    fn press(&mut self, key: Option<Key>, time: u64) -> f32 {
        let pause = self.last_press.map(|last| time.saturating_sub(last));
        self.last_press = Some(time);
        self.mood = 0.86 * self.mood + 0.55 * self.chance();
        let chance = 1.2 * self.chance();
        let speed = on_curve(&PRESS, pause.unwrap_or(u64::MAX));
        let mood = self.mood;
        let finger = self.finger(key);
        let strength = speed + finger.strength + mood + chance;
        finger.pressed = (time, strength);
        strength
    }

    /// How hard a key comes up. A key that went down softly also comes up softly.
    fn release(&mut self, key: Option<Key>, time: u64) -> f32 {
        let chance = 1.5 * self.chance();
        let (since, strength) = std::mem::take(&mut self.finger(key).pressed);
        0.6 * strength + on_curve(&RELEASE, time.saturating_sub(since)) + chance
    }

    fn finger(&mut self, key: Option<Key>) -> &mut Finger {
        let unknown = self.keys.len() - 1;
        &mut self.keys[key.map_or(unknown, Key::index)]
    }

    /// Never the same recording twice in a row, if there is another one.
    fn pick(&mut self, sounds: &[usize], last: usize) -> Option<usize> {
        let last = sounds.iter().position(|sound| *sound == last);
        let repeat = last.filter(|_| sounds.len() > 1);
        let choices = sounds.len() - usize::from(repeat.is_some());
        if choices == 0 {
            return None;
        }
        let mut index = (self.next_random() % choices as u64) as usize;
        if repeat.is_some_and(|repeat| index >= repeat) {
            index += 1;
        }
        sounds.get(index).copied()
    }

    /// From -1 to 1.
    fn random(&mut self) -> f32 {
        (self.next_random() >> 40) as f32 / (1_u32 << 23) as f32 - 1.0
    }

    /// Mostly near 0, seldom far from it, and never more than 2.5 away.
    fn chance(&mut self) -> f32 {
        // The sum of three even ones is almost a bell curve.
        let sum: f32 = (0..3).map(|_| self.random()).sum();
        sum.clamp(-2.5, 2.5)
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

/// `time` is in nanoseconds.
fn on_curve(curve: &Curve, time: u64) -> f32 {
    let ms = time as f32 / MS;
    let [first, ..] = *curve;
    let mut before = first;
    for point in *curve {
        if ms < point.0 {
            let part = (ms - before.0) / (point.0 - before.0).max(1.0);
            return before.1 + (point.1 - before.1) * part.max(0.0);
        }
        before = point;
    }
    before.1
}

fn gain(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

/// How much of each new sample gets through at once: a simple filter that takes away high
/// tones. It adds no delay that anyone could hear.
fn tone(strength: f32) -> f32 {
    // Three decibels softer is about half as bright.
    let highest = (NORMAL_TONE_HZ * 2.0_f32.powf(strength / 3.2)).clamp(3_500.0, 24_000.0);
    1.0 - (-std::f32::consts::TAU * highest / crate::SAMPLE_RATE as f32).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sound;

    fn touch() -> Touch {
        let sounds = |count| vec![Sound::from_samples(vec![0.5]); count];
        Touch::new(Arc::new(Switch::simple(sounds(5), sounds(1))), 7)
    }

    #[test]
    fn uses_every_recording_but_never_twice_in_a_row() {
        let mut touch = touch();
        let mut used = [0; 5];
        let mut last = usize::MAX;
        for time in 0..1_000 {
            let hit = touch.hit(None, Motion::Down, time).unwrap();
            touch.hit(None, Motion::Up, time);
            assert_ne!(hit.sound, last);
            last = hit.sound;
            used[hit.sound] += 1;
        }
        assert!(used.iter().all(|count| *count > 120), "{used:?}");
    }

    #[test]
    fn the_same_recording_again_gets_another_pitch() {
        let widest = |sounds: usize, speed: f32| {
            let sounds = vec![Sound::from_samples(vec![0.5]); sounds];
            let mut switch = Switch::simple(sounds, vec![]);
            switch.variation.speed = speed;
            let mut touch = Touch::new(Arc::new(switch), 7);
            let hits = (0..500).filter_map(|time| touch.hit(None, Motion::Down, time));
            hits.fold(0.0_f32, |widest, hit| widest.max((hit.speed - 1.0).abs()))
        };
        assert!(widest(2, 0.01) <= 0.0101 && widest(1, 0.01) > 0.025);
        // A pack that wants no changes gets none.
        assert_eq!(widest(1, 0.0), 0.0);
    }

    #[test]
    fn changes_stay_small_and_even() {
        let mut touch = touch();
        let hits: Vec<Hit> = (0..2_000)
            .filter_map(|press| touch.hit(None, Motion::Down, press * 300 * MS as u64))
            .collect();
        assert_eq!(hits.len(), 2_000);
        for hit in &hits {
            assert!((0.97..=1.03).contains(&hit.speed));
            assert!((0.4..=2.0).contains(&hit.volume), "{}", hit.volume);
            assert!((0.3..=1.0).contains(&hit.tone), "{}", hit.tone);
        }
        let average = |value: fn(&Hit) -> f32| hits.iter().map(value).sum::<f32>() / 2_000.0;
        assert!((average(|hit| hit.speed) - 1.0).abs() < 0.002);
        assert!((average(|hit| hit.volume) - 1.0).abs() < 0.05);
    }

    #[test]
    fn neighboring_presses_are_not_equally_loud() {
        let mut touch = touch();
        let keys = ["KeyT", "KeyH", "KeyE", "Space"].map(Key::from_name);
        let presses = keys.iter().cycle().take(400).enumerate();
        let volumes: Vec<f32> = presses
            .filter_map(|(i, key)| touch.hit(*key, Motion::Down, i as u64 * 100 * MS as u64))
            .map(|hit| 20.0 * hit.volume.log10())
            .collect();
        let steps = volumes.windows(2).map(|pair| (pair[0] - pair[1]).abs());
        let average = steps.sum::<f32>() / volumes.len() as f32;
        assert!((1.0..3.0).contains(&average), "{average} dB");
    }

    /// The average volume of 500 presses, each after the same pause.
    fn volume(key: &str, pause_ms: u64) -> f32 {
        let (mut touch, key) = (touch(), Key::from_name(key));
        let presses = (0..500).map(|press| press * pause_ms * MS as u64);
        let hits = presses.filter_map(|time| touch.hit(key, Motion::Down, time));
        hits.map(|hit| hit.volume).sum::<f32>() / 500.0
    }

    #[test]
    fn fast_typing_is_lighter_and_a_pause_makes_it_stronger() {
        let after = |ms| volume("KeyF", ms);
        assert!(after(60) < after(110) && after(110) < after(200));
        assert!(after(200) < after(350) && after(350) < after(2_000));
        assert!(after(60) > 0.5 && after(2_000) < 1.4);
    }

    #[test]
    fn little_fingers_are_softer() {
        let of = |key| volume(key, 300);
        assert!(of("KeyA") < of("KeyS") && of("KeyS") < of("KeyD"));
        assert!(of("KeyD") < of("KeyF"));
        assert_eq!(of("KeyF"), of("Space"));
        for name in FINGERS.iter().flat_map(|(_, names)| *names) {
            assert!(Key::from_name(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_softer_press_is_duller_and_a_short_one_comes_up_softly() {
        assert!(tone(-6.0) < tone(-3.0) && tone(-3.0) < tone(0.0) && tone(0.0) < 1.0);
        let up_after = |held_ms: u64| {
            let mut touch = touch();
            let presses = (0..500).map(|press| press * 1_000 * MS as u64);
            let hits = presses.filter_map(|time| {
                touch.hit(None, Motion::Down, time);
                touch.hit(None, Motion::Up, time + held_ms * MS as u64)
            });
            hits.map(|hit| hit.volume).sum::<f32>() / 500.0
        };
        assert!(up_after(50) < up_after(100) && up_after(100) < up_after(200));
    }

    #[test]
    fn a_switch_without_sounds_stays_silent() {
        let mut touch = Touch::new(Arc::new(Switch::simple(vec![], vec![])), 1);
        assert_eq!(touch.hit(None, Motion::Down, 0), None);
    }
}
