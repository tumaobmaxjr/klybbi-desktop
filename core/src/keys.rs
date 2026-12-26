use std::collections::HashMap;

/// Windows waits at most 1 second before a held key starts repeating, then
/// repeats faster. A longer gap means the release was missed, for example
/// because the PC was locked or an administrator window was in front.
const MISSED_RELEASE_NS: u64 = 1_200_000_000;

/// Remembers which keys are down, so a held key makes one sound.
///
/// Kept in memory only, and only while a key is down.
#[derive(Default)]
pub struct HeldKeys {
    last_seen: HashMap<(isize, u32), u64>,
}

impl HeldKeys {
    /// Returns `true` for a real press and `false` for an automatic repeat.
    pub fn press(&mut self, keyboard: isize, key: u32, now: u64) -> bool {
        match self.last_seen.insert((keyboard, key), now) {
            None => true,
            Some(last) => now.saturating_sub(last) > MISSED_RELEASE_NS,
        }
    }

    /// Returns `false` if the key wasn't known to be down.
    pub fn release(&mut self, keyboard: isize, key: u32) -> bool {
        self.last_seen.remove(&(keyboard, key)).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    #[test]
    fn a_held_key_counts_once() {
        let mut keys = HeldKeys::default();
        assert!(keys.press(1, 30, 0));
        assert!(!keys.press(1, 30, 1_000 * MS));
        for repeat in 1..100 {
            assert!(!keys.press(1, 30, (1_000 + repeat * 33) * MS));
        }
    }

    #[test]
    fn fast_presses_all_count() {
        let mut keys = HeldKeys::default();
        for time in 0..10 {
            assert!(keys.press(1, 30, time * MS));
            keys.release(1, 30);
        }
    }

    #[test]
    fn keys_and_keyboards_are_separate() {
        let mut keys = HeldKeys::default();
        assert!(keys.press(1, 30, 0));
        assert!(keys.press(1, 31, 0));
        assert!(keys.press(2, 30, 0));
        keys.release(2, 30);
        assert!(!keys.press(1, 30, MS));
    }

    #[test]
    fn a_missed_release_does_not_silence_the_key() {
        let mut keys = HeldKeys::default();
        assert!(keys.press(1, 30, 0));
        assert!(keys.press(1, 30, 5_000 * MS));
    }

    #[test]
    fn a_release_without_a_press_does_not_count() {
        let mut keys = HeldKeys::default();
        assert!(!keys.release(1, 30));
        keys.press(1, 30, 0);
        assert!(keys.release(1, 30));
        assert!(!keys.release(1, 30));
    }
}
