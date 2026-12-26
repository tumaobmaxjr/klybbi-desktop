//! Klybbi engine: listens to keys and plays sound.

mod audio;
mod clock;

use anyhow::{Context, Result};
use audio::{Audio, Play};
use klybbi_core::{Mixer, Sound};
use std::time::Duration;

/// Debug builds stop if the audio callback allocates memory.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const CUSTARD: &[u8] = include_bytes!("../../profiles/custard/sounds/key_down_1.wav");

fn main() -> Result<()> {
    let sound = Sound::from_wav(CUSTARD).context("the built-in sound is broken")?;
    let mut audio = Audio::start(Mixer::new(sound), None)?;

    println!("Playing Custard 5 times.");
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(500));
        audio.play(Play {
            pressed_at: clock::now(),
        });
    }
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}
