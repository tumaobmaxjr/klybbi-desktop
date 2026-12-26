//! The built-in switch, until profiles are loaded from zip files (milestone 4).

use anyhow::{Context, Result};
use klybbi_core::{KeyKind, Motion, Sound, Switch};

macro_rules! wav {
    ($name:literal) => {
        include_bytes!(concat!("../../profiles/custard/sounds/", $name, ".wav")).as_slice()
    };
}

/// Enter has no release sound of its own, so it uses the normal one.
const SOUNDS: [(KeyKind, Motion, &[&[u8]]); 7] = [
    (
        KeyKind::Normal,
        Motion::Down,
        &[
            wav!("key_down_1"),
            wav!("key_down_2"),
            wav!("key_down_3"),
            wav!("key_down_4"),
            wav!("key_down_5"),
        ],
    ),
    (KeyKind::Normal, Motion::Up, &[wav!("key_up_1")]),
    (KeyKind::Space, Motion::Down, &[wav!("space_down_1")]),
    (KeyKind::Space, Motion::Up, &[wav!("space_up_1")]),
    (KeyKind::Enter, Motion::Down, &[wav!("enter_down_1")]),
    (
        KeyKind::Backspace,
        Motion::Down,
        &[wav!("backspace_down_1")],
    ),
    (KeyKind::Backspace, Motion::Up, &[wav!("backspace_up_1")]),
];

pub fn load() -> Result<Switch> {
    let mut switch = Switch::default();
    for (kind, motion, files) in SOUNDS {
        let sounds = files
            .iter()
            .map(|file| Sound::from_wav(file))
            .collect::<Result<Vec<_>, _>>()
            .context("the built-in sound is broken")?;
        switch.add(kind, motion, sounds);
    }
    Ok(switch)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quiet start would be heard as delay.
    #[test]
    fn every_sound_starts_right_away_and_leaves_headroom() {
        let switch = load().unwrap();
        assert_eq!(switch.sounds().len(), 11);
        for (index, sound) in switch.sounds().iter().enumerate() {
            let peak = sound.samples().iter().fold(0.0_f32, |p, s| p.max(s.abs()));
            assert!(
                (0.25..0.75).contains(&peak),
                "sound {index} peaks at {peak}"
            );
            let start = sound.samples().iter().position(|s| s.abs() > peak / 2.0);
            assert!(start.unwrap() < 48, "sound {index} starts too late");
        }
    }
}
