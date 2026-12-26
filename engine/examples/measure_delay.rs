//! Measures the delay from a key press to the sound leaving Windows' mixer.
//!
//! Start `klybbi-engine` first, stop any music, then run this. It presses F24,
//! a key almost nothing uses, and listens to the PC's own output. Nothing is
//! saved. The speaker's own delay comes on top, so also check with a phone.
//!
//! Windows' recording side can shift all results by one audio step, about 10 ms,
//! from run to run. Run it a few times, and not right after a build.
//!
//! `cargo run --example measure_delay -- 50` types so fast that sounds overlap.

use anyhow::{Context, Result, ensure};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VK_F24,
};

#[path = "../src/clock.rs"]
mod clock;

const PRESSES: u64 = 60;

/// A sound has started when it reaches this part of the loudest level heard. The end of
/// the last sound is quieter than this, so overlapping sounds can be measured too.
const START_LEVEL: f32 = 0.5;

fn main() -> Result<()> {
    let gap_ms = std::env::args().nth(1).map_or(Ok(220), |gap| gap.parse())?;
    ensure!(
        gap_ms >= 50,
        "use at least 50 ms, so sounds can be told apart"
    );

    let device = cpal::default_host()
        .default_output_device()
        .context("no speakers or headphones found")?;
    let config: cpal::StreamConfig = device.default_output_config()?.into();
    let channels = usize::from(config.channels);
    let frame_ns = 1_000_000_000.0 / f64::from(config.sample_rate);

    let (recorder, recording) = mpsc::channel::<(u64, Vec<f32>)>();
    let stream = device.build_input_stream(
        config,
        move |data: &[f32], info: &cpal::InputCallbackInfo| {
            let start = info.timestamp().capture.as_nanos() as u64;
            let levels = data
                .chunks(channels)
                .map(|frame| frame.iter().fold(0.0_f32, |level, s| level.max(s.abs())))
                .collect();
            let _ = recorder.send((start, levels));
        },
        |error| eprintln!("Audio problem: {error}"),
        None,
    )?;
    stream.play()?;
    std::thread::sleep(Duration::from_millis(500));

    let mut presses = Vec::new();
    for press in 0..PRESSES {
        presses.push(clock::now());
        send_key(KEYBD_EVENT_FLAGS(0))?;
        std::thread::sleep(Duration::from_millis(20));
        send_key(KEYEVENTF_KEYUP)?;
        // Uneven gaps, so presses land at every point of the audio buffer.
        std::thread::sleep(Duration::from_micros(
            (gap_ms - 20) * 1_000 + press * 7_300 % 20_000,
        ));
    }
    std::thread::sleep(Duration::from_millis(300));
    drop(stream);

    let levels: Vec<(u64, f32)> = recording
        .iter()
        .flat_map(|(start, levels)| {
            let time = move |index: usize| start + (index as f64 * frame_ns) as u64;
            levels
                .into_iter()
                .enumerate()
                .map(move |(index, level)| (time(index), level))
        })
        .collect();
    let loudest = levels
        .iter()
        .fold(0.0_f32, |max, (_, level)| max.max(*level));
    ensure!(
        loudest > 0.0,
        "no sound found. Is klybbi-engine running, and is the PC unmuted?"
    );

    let mut delays: Vec<f64> = presses
        .iter()
        .filter_map(|press| {
            let after = levels.partition_point(|(time, _)| time <= press);
            let (sound, _) = levels[after..]
                .iter()
                .find(|(_, level)| *level > loudest * START_LEVEL)?;
            let delay = (sound - press) as f64 / 1_000_000.0;
            (delay < 100.0).then_some(delay)
        })
        .collect();
    delays.sort_unstable_by(f64::total_cmp);

    println!("Presses: {PRESSES}, sounds heard: {}", delays.len());
    ensure!(
        !delays.is_empty(),
        "the sounds don't match the key presses. Is other audio playing?"
    );
    println!(
        "Delay: best {:.1} ms, middle {:.1} ms, slowest 5% {:.1} ms, worst {:.1} ms",
        delays[0],
        delays[delays.len() / 2],
        delays[delays.len() * 95 / 100],
        delays[delays.len() - 1]
    );
    Ok(())
}

fn send_key(flags: KEYBD_EVENT_FLAGS) -> Result<()> {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_F24,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    // SAFETY: `input` is a complete keyboard event, and the size matches its type.
    let sent = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    ensure!(sent == 1, "Windows blocked the test key press");
    Ok(())
}
