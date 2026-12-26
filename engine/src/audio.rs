//! Plays sounds on their own thread. While playing, it must never allocate,
//! wait on a lock or touch files.

use crate::clock;
use crate::output::{Output, Wake};
use anyhow::{Context, Result};
use assert_no_alloc::assert_no_alloc;
use klybbi_core::{Hit, Mixer};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
use windows::core::w;

/// How many key messages can wait for the audio thread. More are dropped.
const QUEUE_SIZE: usize = 64;

/// A sound that would start later than this is skipped, so a busy PC never
/// plays a burst of old keys.
const TOO_LATE_NS: u64 = 100_000_000;

/// The lane that all sounds continue in.
const MAIN_LANE: usize = 0;

/// How long to wait before opening the audio device again after a problem.
const RETRY: Duration = Duration::from_millis(500);

/// Asks for one sound. It says which sound to play, never which key was pressed.
#[derive(Debug, Clone, Copy)]
pub struct Play {
    pub hit: Hit,
    pub pressed_at: u64,
}

/// For measuring. It never says which key was pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Report {
    /// Nanoseconds from a key press until its sound was handed to Windows.
    Delay(u64),
    /// The audio thread was too late, so there was a gap in the sound.
    Gap,
}

pub struct Audio {
    queue: Producer<Play>,
    wake: Arc<Wake>,
}

impl Audio {
    /// Starts the audio thread. It runs until the program ends, and opens the
    /// device again by itself after unplugging or sleep.
    ///
    /// `reports` is only for measuring.
    pub fn start(mixer: Mixer, reports: Option<Producer<Report>>) -> Result<Self> {
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let mut callback = Callback {
            mixer,
            messages,
            reports,
        };
        let wake = Arc::new(Wake::new()?);
        let audio_wake = Arc::clone(&wake);
        clock::now(); // Set the clock up here, so the audio thread never has to.
        std::thread::Builder::new()
            .name("klybbi-audio".into())
            .spawn(move || {
                prepare_thread();
                loop {
                    if let Err(error) = play_until_error(&mut callback, &audio_wake) {
                        eprintln!("Audio problem, trying again: {error:#}");
                    }
                    std::thread::sleep(RETRY);
                }
            })
            .context("couldn't start the audio thread")?;
        Ok(Self { queue, wake })
    }

    /// Never waits. If the queue is full, the sound is dropped.
    pub fn play(&mut self, message: Play) {
        let _ = self.queue.push(message);
        self.wake.wake();
    }
}

/// Sets up COM and asks Windows to run this thread before normal programs.
fn prepare_thread() {
    let mut task = 0;
    // SAFETY: called once, at the start of a thread that nothing else has set up.
    // Both settings last until the thread ends. Without the priority it still works.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &raw mut task);
    }
}

fn play_until_error(callback: &mut Callback, wake: &Wake) -> Result<()> {
    let output = Output::open()?;
    let channels = output.channels();
    let step_ns = output.step_ns();
    let mut last_main = 0;
    println!(
        "Audio is ready, in steps of {:.1} ms.",
        step_ns as f64 / 1e6
    );
    loop {
        output.wait(wake)?;
        if output.is_empty(MAIN_LANE)? {
            // Windows took a step. Sounds from extra lanes it also took now go on in the main lane.
            for lane in 1..output.lanes() {
                if output.is_empty(lane)? {
                    callback.mixer.move_to_main(lane);
                }
            }
        }
        for lane in 0..output.lanes() {
            if !callback.has_work(lane) || !output.has_room(lane)? {
                continue;
            }
            let now = clock::now();
            if lane == MAIN_LANE {
                if !callback.mixer.is_silent() && now.saturating_sub(last_main) > step_ns * 2 {
                    callback.report(Report::Gap);
                }
                last_main = now;
            }
            output.write(lane, |out| {
                assert_no_alloc(|| callback.run(lane, out, channels, now));
            })?;
        }
    }
}

struct Callback {
    mixer: Mixer,
    messages: Consumer<Play>,
    reports: Option<Producer<Report>>,
}

impl Callback {
    /// `false` means that `run` would only write silence. Only new sounds start in extra lanes.
    fn has_work(&self, lane: usize) -> bool {
        !self.messages.is_empty() || (lane == MAIN_LANE && !self.mixer.is_silent())
    }

    fn report(&mut self, report: Report) {
        if let Some(reports) = &mut self.reports {
            let _ = reports.push(report);
        }
    }

    /// Starts all new sounds in this lane and writes its next step.
    fn run(&mut self, lane: usize, out: &mut [f32], channels: usize, now: u64) {
        for _ in 0..QUEUE_SIZE {
            let Ok(message) = self.messages.pop() else {
                break;
            };
            let delay = now.saturating_sub(message.pressed_at);
            if delay > TOO_LATE_NS {
                continue;
            }
            self.mixer.play(lane, message.hit);
            self.report(Report::Delay(delay));
        }
        self.mixer.render(lane, out, channels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klybbi_core::{Key, Motion, Touch};

    const NOW: u64 = 10_000_000_000;

    const PLAY: Play = Play {
        hit: Hit {
            sound: 0,
            speed: 1.02,
            volume: 1.1,
        },
        pressed_at: NOW,
    };

    fn callback() -> (Producer<Play>, Consumer<Report>, Callback) {
        let switch = Arc::new(
            crate::builtin::load(crate::builtin::FIRST)
                .unwrap()
                .unwrap()
                .switch,
        );
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let (reports, measured) = RingBuffer::new(QUEUE_SIZE);
        let callback = Callback {
            mixer: Mixer::new(switch),
            messages,
            reports: Some(reports),
        };
        (queue, measured, callback)
    }

    #[test]
    fn a_full_queue_plays_without_allocating() {
        let (mut queue, mut measured, mut callback) = callback();
        while queue.push(PLAY).is_ok() {}
        let mut out = [0.0; 960];
        assert_no_alloc(|| callback.run(MAIN_LANE, &mut out, 2, NOW + 1));
        assert!(out.iter().any(|sample| *sample != 0.0));
        assert_eq!(measured.pop(), Ok(Report::Delay(1)));
    }

    #[test]
    fn late_keys_are_dropped() {
        let (mut queue, mut measured, mut callback) = callback();
        queue.push(PLAY).unwrap();
        let mut out = [0.0; 960];
        assert!(callback.has_work(MAIN_LANE));
        callback.run(MAIN_LANE, &mut out, 2, NOW + TOO_LATE_NS + 1);
        assert_eq!(out, [0.0; 960]);
        assert!(!callback.has_work(MAIN_LANE));
        assert!(measured.pop().is_err());
    }

    #[test]
    fn ten_keys_at_once_are_not_too_loud() {
        let switch = Arc::new(
            crate::builtin::load(crate::builtin::FIRST)
                .unwrap()
                .unwrap()
                .switch,
        );
        let mut touch = Touch::new(Arc::clone(&switch), 3);
        let mut mixer = Mixer::new(switch);
        for _ in 0..10 {
            mixer.play(
                MAIN_LANE,
                touch.hit(Key::from_name("Space"), Motion::Down, 0).unwrap(),
            );
        }
        let mut out = [0.0; 9_600];
        mixer.render(MAIN_LANE, &mut out, 2);
        let peak = out.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!((0.79..=0.8).contains(&peak), "peak is {peak}");
    }
}
