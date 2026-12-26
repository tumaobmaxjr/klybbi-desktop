//! Switches that come with the app.

use anyhow::{Context, Result};
use klybbi_core::Profile;

const CUSTARD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/custard.zip"));

pub fn custard() -> Result<Profile> {
    Profile::from_zip(CUSTARD).context("the built-in switch is broken")
}

#[cfg(test)]
mod tests {
    use super::*;
    use klybbi_core::{Key, Motion};

    /// A quiet start would be heard as delay.
    #[test]
    fn every_sound_starts_right_away_and_leaves_headroom() {
        let custard = custard().unwrap();
        assert_eq!(custard.files.len(), 11);
        for (file, sound) in custard.files.iter().zip(custard.switch.sounds()) {
            let peak = sound.samples().iter().fold(0.0_f32, |p, s| p.max(s.abs()));
            assert!((0.25..0.75).contains(&peak), "{file} peaks at {peak}");
            let start = sound.samples().iter().position(|s| s.abs() > peak / 2.0);
            assert!(start.unwrap() < 48, "{file} starts too late");
        }
    }

    #[test]
    fn has_a_sound_for_every_key() {
        let custard = custard().unwrap();
        assert!(custard.notes.is_empty());
        for key in Key::all().map(Some).chain([None]) {
            for motion in [Motion::Down, Motion::Up] {
                assert!(!custard.switch.choice(key, motion).sounds.is_empty());
            }
        }
    }
}
