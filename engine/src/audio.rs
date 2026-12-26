//! Plays sounds on their own thread. While playing, it must never allocate,
//! wait on a lock or touch files.

use crate::clock;
use crate::output::{Output, Wake};
use anyhow::{Context, Result};
use assert_no_alloc::assert_no_alloc;
use klybbi_core::Mixer;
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

/// How long to wait before opening the audio device again after a problem.
const RETRY: Duration = Duration::from_millis(500);

/// Asks for one sound. It never says which key was pressed.
#[derive(Debug, Clone, Copy)]
pub struct Play {
    pub pressed_at: u64,
}

pub struct Audio {
    queue: Producer<Play>,
    wake: Arc<Wake>,
}

impl Audio {
    /// Starts the audio thread. It runs until the program ends, and opens the
    /// device again by itself after unplugging or sleep.
    ///
    /// For measuring, `delays` gets the time in nanoseconds from each press until its
    /// sound is handed to Windows.
    pub fn start(mixer: Mixer, delays: Option<Producer<u64>>) -> Result<Self> {
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let mut callback = Callback {
            mixer,
            messages,
            delays,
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
    let mut output = Output::open()?;
    let channels = output.channels();
    println!("Audio is ready, in steps of {:.1} ms.", output.step_ms());
    loop {
        output.write(wake, |out| {
            assert_no_alloc(|| callback.run(out, channels, clock::now()))
        })?;
    }
}

struct Callback {
    mixer: Mixer,
    messages: Consumer<Play>,
    delays: Option<Producer<u64>>,
}

impl Callback {
    /// Returns `false`, and leaves `out` alone, when there is nothing to play.
    fn run(&mut self, out: &mut [f32], channels: usize, now: u64) -> bool {
        for _ in 0..QUEUE_SIZE {
            let Ok(message) = self.messages.pop() else {
                break;
            };
            let delay = now.saturating_sub(message.pressed_at);
            if delay > TOO_LATE_NS {
                continue;
            }
            self.mixer.play();
            if let Some(delays) = &mut self.delays {
                let _ = delays.push(delay);
            }
        }
        if self.mixer.is_silent() {
            return false;
        }
        self.mixer.render(out, channels);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klybbi_core::Sound;

    const NOW: u64 = 10_000_000_000;

    fn callback() -> (Producer<Play>, Consumer<u64>, Callback) {
        let sound = Sound::from_wav(crate::CUSTARD).unwrap();
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let (delays, measured) = RingBuffer::new(QUEUE_SIZE);
        let callback = Callback {
            mixer: Mixer::new(sound),
            messages,
            delays: Some(delays),
        };
        (queue, measured, callback)
    }

    #[test]
    fn a_full_queue_plays_without_allocating() {
        let (mut queue, mut measured, mut callback) = callback();
        while queue.push(Play { pressed_at: NOW }).is_ok() {}
        let mut out = [0.0; 960];
        assert!(assert_no_alloc(|| callback.run(&mut out, 2, NOW + 1)));
        assert!(out.iter().any(|sample| *sample != 0.0));
        assert_eq!(measured.pop(), Ok(1));
    }

    #[test]
    fn late_keys_are_dropped() {
        let (mut queue, mut measured, mut callback) = callback();
        queue.push(Play { pressed_at: NOW }).unwrap();
        let mut out = [0.0; 960];
        assert!(!callback.run(&mut out, 2, NOW + TOO_LATE_NS + 1));
        assert!(measured.pop().is_err());
    }
}
