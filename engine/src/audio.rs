//! Plays sounds on their own thread. While playing, it must never allocate,
//! wait on a lock or touch files.

use crate::clock;
use crate::output::{Output, Wake};
use anyhow::{Context, Result};
use assert_no_alloc::assert_no_alloc;
use klybbi_core::{Hit, Mixer, Switch};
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
#[derive(Debug)]
struct Play {
    switch: Arc<Switch>,
    hit: Hit,
    pressed_at: u64,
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
    switch: Arc<Switch>,
    /// Switches that may still be playing. They are freed here, never on the audio thread.
    old_switches: Vec<Arc<Switch>>,
}

impl Audio {
    /// Starts the audio thread. It runs until the program ends, and opens the
    /// device again by itself after unplugging or sleep.
    ///
    /// `reports` is only for measuring.
    pub fn start(switch: Arc<Switch>, reports: Option<Producer<Report>>) -> Result<Self> {
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let mut callback = Callback {
            mixer: Mixer::default(),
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
        Ok(Self {
            queue,
            wake,
            switch,
            old_switches: Vec::new(),
        })
    }

    /// Plays the next sounds with another switch. Sounds that are playing go on.
    pub fn change_switch(&mut self, switch: Arc<Switch>) {
        forget_silent(&mut self.old_switches);
        let old = std::mem::replace(&mut self.switch, switch);
        self.old_switches.push(old);
    }

    /// Never waits. If the queue is full, the sound is dropped.
    pub fn play(&mut self, hit: Hit, pressed_at: u64) {
        let _ = self.queue.push(Play {
            switch: Arc::clone(&self.switch),
            hit,
            pressed_at,
        });
        self.wake.wake();
    }
}

/// Frees the switches that nothing plays any more.
fn forget_silent(switches: &mut Vec<Arc<Switch>>) {
    switches.retain(|switch| Arc::strong_count(switch) > 1);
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
            self.mixer.play(lane, message.switch, message.hit);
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

    fn switch() -> Arc<Switch> {
        let profile = crate::builtin::load(crate::builtin::FIRST).unwrap();
        Arc::new(profile.unwrap().switch)
    }

    fn play(switch: &Arc<Switch>) -> Play {
        Play {
            switch: Arc::clone(switch),
            hit: Hit {
                sound: 0,
                speed: 1.02,
                volume: 1.1,
                tone: 0.7,
            },
            pressed_at: NOW,
        }
    }

    fn callback() -> (Producer<Play>, Consumer<Report>, Callback) {
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let (reports, measured) = RingBuffer::new(QUEUE_SIZE);
        let callback = Callback {
            mixer: Mixer::default(),
            messages,
            reports: Some(reports),
        };
        (queue, measured, callback)
    }

    #[test]
    fn a_full_queue_plays_without_allocating() {
        let (mut queue, mut measured, mut callback) = callback();
        let switch = switch();
        while queue.push(play(&switch)).is_ok() {}
        let mut out = [0.0; 960];
        assert_no_alloc(|| callback.run(MAIN_LANE, &mut out, 2, NOW + 1));
        assert!(out.iter().any(|sample| *sample != 0.0));
        assert_eq!(measured.pop(), Ok(Report::Delay(1)));
    }

    /// Changing the switch while typing must not free memory on the audio thread.
    #[test]
    fn an_old_switch_is_kept_until_its_last_sound_ended() {
        let (mut queue, _measured, mut callback) = callback();
        let mut old = vec![switch()];
        queue.push(play(&old[0])).unwrap();
        forget_silent(&mut old);
        assert_eq!(old.len(), 1, "its sound still waits");

        let mut out = vec![0.0; 9_600];
        callback.run(MAIN_LANE, &mut out[..960], 2, NOW);
        forget_silent(&mut old);
        assert_eq!(old.len(), 1, "its sound still plays");

        while !callback.mixer.is_silent() {
            assert_no_alloc(|| callback.run(MAIN_LANE, &mut out, 2, NOW));
        }
        forget_silent(&mut old);
        assert!(old.is_empty());
    }

    #[test]
    fn late_keys_are_dropped() {
        let (mut queue, mut measured, mut callback) = callback();
        queue.push(play(&switch())).unwrap();
        let mut out = [0.0; 960];
        assert!(callback.has_work(MAIN_LANE));
        callback.run(MAIN_LANE, &mut out, 2, NOW + TOO_LATE_NS + 1);
        assert_eq!(out, [0.0; 960]);
        assert!(!callback.has_work(MAIN_LANE));
        assert!(measured.pop().is_err());
    }

    #[test]
    fn ten_keys_at_once_are_not_too_loud() {
        let switch = switch();
        let mut touch = Touch::new(Arc::clone(&switch), 3);
        let mut mixer = Mixer::default();
        for _ in 0..10 {
            mixer.play(
                MAIN_LANE,
                Arc::clone(&switch),
                touch.hit(Key::from_name("Space"), Motion::Down, 0).unwrap(),
            );
        }
        let mut out = [0.0; 9_600];
        mixer.render(MAIN_LANE, &mut out, 2);
        let peak = out.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!((0.79..=0.8).contains(&peak), "peak is {peak}");
    }
}
