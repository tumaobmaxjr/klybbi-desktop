//! Switches that come with the app: every folder in `profiles/`.

use anyhow::{Context, Result};
use klybbi_core::Profile;

// `SWITCHES`: the folder name and the zip of each switch, made by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/switches.rs"));

/// The switch that plays when nothing else is chosen.
pub const FIRST: &str = "custard";

/// The exact id of a built-in switch. Capital letters don't matter.
pub fn id(name: &str) -> Option<&'static str> {
    let mut ids = SWITCHES.iter().map(|(id, _)| *id);
    ids.find(|id| id.eq_ignore_ascii_case(name))
}

/// `None` if no built-in switch has this id.
pub fn load(id: &str) -> Option<Result<Profile>> {
    let (_, zip) = SWITCHES.iter().find(|(switch, _)| *switch == id)?;
    Some(Profile::from_zip(zip).context("this built-in switch is broken"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use klybbi_core::{Key, Motion};

    fn all() -> impl Iterator<Item = (&'static str, Profile)> {
        SWITCHES
            .iter()
            .map(|(name, _)| (*name, load(name).unwrap().unwrap()))
    }

    #[test]
    fn all_switches_are_built_in() {
        let names: Vec<_> = all().map(|(name, _)| name).collect();
        assert_eq!(
            names,
            [
                "bamboo", "bluebird", "boing", "cocoa", "cookie", "custard", "fluff", "glacier",
                "grape", "lagoon", "midnight", "onyx", "pepper", "plum", "poppy", "raindrop",
                "ruby", "thunder",
            ]
        );
        assert!(load(FIRST).is_some());
        assert_eq!(id("Thunder"), Some("thunder"));
        assert!(load("no such switch").is_none());
    }

    /// A quiet start would be heard as delay.
    #[test]
    fn every_sound_starts_right_away_and_leaves_headroom() {
        for (name, profile) in all() {
            for (file, sound) in profile.files.iter().zip(profile.switch.sounds()) {
                let samples = sound.samples();
                let peak = samples.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
                assert!(
                    (0.25..0.75).contains(&peak),
                    "{name}: {file} peaks at {peak}"
                );
                let start = samples.iter().position(|s| s.abs() > peak / 2.0);
                assert!(start.unwrap() < 48, "{name}: {file} starts too late");
            }
        }
    }

    #[test]
    fn every_key_has_a_sound() {
        for (name, profile) in all() {
            assert!(profile.notes.is_empty(), "{name}: {:?}", profile.notes);
            for key in Key::all().map(Some).chain([None]) {
                for motion in [Motion::Down, Motion::Up] {
                    let choice = profile.switch.choice(key, motion);
                    assert!(!choice.sounds.is_empty(), "{name}");
                }
            }
        }
    }

    /// Changing the switch must not change how loud typing is.
    #[test]
    fn normal_presses_are_equally_loud() {
        for (name, profile) in all() {
            for sound in &profile.switch.choice(None, Motion::Down).sounds {
                let loudness = heard(profile.switch.sounds()[*sound].samples());
                assert!((1.95..2.15).contains(&loudness), "{name}: {loudness}");
            }
        }
    }

    /// Ears hardly notice deep tones, so tones below about 700 Hz count less.
    fn heard(samples: &[f32]) -> f32 {
        let smoothing = 1.0 - (-std::f32::consts::TAU * 700.0 / 48_000.0).exp();
        let mut low = 0.0;
        let energy = samples.iter().map(|sample| {
            low += smoothing * (sample - low);
            (sample - low).powi(2)
        });
        energy.sum::<f32>().sqrt()
    }

    #[test]
    fn every_switch_is_credited() {
        let credits = include_str!("../../CREDITS.md");
        for (name, profile) in all() {
            let section = credits.split("\n## ").find(|section| {
                section.lines().next().map(str::trim) == Some(profile.name.as_str())
            });
            let section = section.unwrap_or_else(|| panic!("{name} is not in CREDITS.md"));
            assert!(section.contains("**License checked:**"), "{name}");
            let recorded_from = profile.description.strip_prefix("Recorded from ");
            let recorded_from = recorded_from.unwrap().trim_end_matches('.');
            let line = format!("**Recorded from:** {recorded_from}");
            assert!(section.contains(&line), "{name}: {line}");
        }
    }
}
