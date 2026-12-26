//! Klybbi engine: listens to keys and plays sound.

mod audio;
mod clock;
mod input;
mod output;

use anyhow::{Context, Result};
use audio::{Audio, Play, Report};
use klybbi_core::{Mixer, Sound};
use rtrb::{Consumer, RingBuffer};
use std::time::Duration;

/// Debug builds stop if the audio callback allocates memory.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const CUSTARD: &[u8] = include_bytes!("../../profiles/custard/sounds/key_down_1.wav");

fn main() -> Result<()> {
    let measure = std::env::args().any(|argument| argument == "--measure");

    let sound = Sound::from_wav(CUSTARD).context("the built-in sound is broken")?;
    let reports = measure.then(|| {
        let (sender, receiver) = RingBuffer::new(1024);
        std::thread::spawn(move || print_reports(receiver));
        sender
    });
    let mut audio = Audio::start(Mixer::new(sound), reports)?;
    input::listen(move |pressed_at| audio.play(Play { pressed_at }))?;

    println!("Klybbi is on. Type in any program. Press Ctrl+C here to stop.");
    input::run_messages()
}

/// Shows only how long sounds took, never which keys were pressed.
fn print_reports(mut receiver: Consumer<Report>) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let mut delays = Vec::new();
        let mut gaps = 0;
        while let Ok(report) = receiver.pop() {
            match report {
                Report::Delay(delay) => delays.push(delay),
                Report::Gap => gaps += 1,
            }
        }
        delays.sort_unstable();
        let (Some(best), Some(worst)) = (delays.first(), delays.last()) else {
            continue;
        };
        let ms = |ns: u64| ns as f64 / 1_000_000.0;
        println!(
            "{} sounds, {gaps} gaps. Key to Windows: best {:.1} ms, middle {:.1} ms, worst {:.1} ms",
            delays.len(),
            ms(*best),
            ms(delays[delays.len() / 2]),
            ms(*worst)
        );
    }
}
