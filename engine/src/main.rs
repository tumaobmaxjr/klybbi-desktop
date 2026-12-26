//! Klybbi engine: listens to keys and plays sound.

mod audio;
mod builtin;
mod clock;
mod input;
mod output;

use anyhow::{Context, Result, ensure};
use audio::{Audio, Play, Report};
use klybbi_core::{LARGEST_ZIP, Mixer, Profile, Touch};
use rtrb::{Consumer, RingBuffer};
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Debug builds stop if the audio callback allocates memory.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() -> Result<()> {
    let mut measure = false;
    // The name of a built-in switch, or a sound pack zip.
    let mut switch = OsString::from(builtin::FIRST);
    for argument in std::env::args_os().skip(1) {
        if argument == "--measure" {
            measure = true;
        } else {
            switch = argument;
        }
    }

    let profile = match switch.to_str().and_then(builtin::load) {
        Some(profile) => profile?,
        None => read_pack(Path::new(&switch))?,
    };
    println!("Switch: {} by {}", profile.name, profile.author);
    for note in &profile.notes {
        println!("Note: {note}");
    }

    let switch = Arc::new(profile.switch);
    let mut touch = Touch::new(Arc::clone(&switch), clock::now());
    let reports = measure.then(|| {
        let (sender, receiver) = RingBuffer::new(1024);
        std::thread::spawn(move || print_reports(receiver));
        sender
    });
    let mut audio = Audio::start(Mixer::new(switch), reports)?;
    input::listen(move |key, motion, pressed_at| {
        if let Some(hit) = touch.hit(key, motion, pressed_at) {
            audio.play(Play { hit, pressed_at });
        }
    })?;

    println!("Klybbi is on. Type in any program. Press Ctrl+C here to stop.");
    input::run_messages()
}

fn read_pack(path: &Path) -> Result<Profile> {
    let size = std::fs::metadata(path)
        .with_context(|| {
            let names: Vec<_> = builtin::SWITCHES.iter().map(|(name, _)| *name).collect();
            let names = names.join(", ");
            format!("no sound pack here, and no built-in switch has this name. Built in: {names}")
        })?
        .len();
    ensure!(size <= LARGEST_ZIP, "this sound pack is too big");
    let bytes = std::fs::read(path).context("can't open this sound pack")?;
    Ok(Profile::from_zip(&bytes)?)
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
