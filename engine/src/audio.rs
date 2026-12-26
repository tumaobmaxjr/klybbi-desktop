//! Plays sounds. The callback must never allocate, wait or touch files.

use crate::clock;
use anyhow::{Context, Result};
use assert_no_alloc::assert_no_alloc;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use klybbi_core::{Mixer, SAMPLE_RATE};
use rtrb::{Consumer, Producer, RingBuffer};

/// How many key messages can wait for the audio thread. More are dropped.
const QUEUE_SIZE: usize = 64;

/// A sound that would start later than this is skipped, so a busy PC never
/// plays a burst of old keys.
const TOO_LATE_NS: u64 = 100_000_000;

const CHANNELS: u16 = 2;

/// Asks for one sound. It never says which key was pressed.
#[derive(Debug, Clone, Copy)]
pub struct Play {
    pub pressed_at: u64,
}

pub struct Audio {
    _stream: cpal::Stream,
    queue: Producer<Play>,
}

impl Audio {
    /// Opens the default output and keeps it ready.
    ///
    /// Each played sound sends its delay in nanoseconds to `delays`, for measuring.
    pub fn start(mixer: Mixer, delays: Option<Producer<u64>>) -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .context("no speakers or headphones found")?;
        let config = cpal::StreamConfig {
            channels: CHANNELS,
            sample_rate: SAMPLE_RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let (queue, messages) = RingBuffer::new(QUEUE_SIZE);
        let mut callback = Callback {
            mixer,
            messages,
            delays,
        };
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let playback = info.timestamp().playback.as_nanos();
                    let playback = u64::try_from(playback).unwrap_or(u64::MAX);
                    assert_no_alloc(|| callback.run(out, clock::now(), playback));
                },
                |error| eprintln!("Audio problem: {error}"),
                None,
            )
            .context("couldn't open the audio output")?;
        clock::now(); // Set the clock up here, so the callback never has to.
        stream.play().context("couldn't start the audio output")?;
        Ok(Self {
            _stream: stream,
            queue,
        })
    }

    /// Never waits. If the queue is full, the sound is dropped.
    pub fn play(&mut self, message: Play) {
        let _ = self.queue.push(message);
    }
}

struct Callback {
    mixer: Mixer,
    messages: Consumer<Play>,
    delays: Option<Producer<u64>>,
}

impl Callback {
    /// `now` is the current time, and `playback` is when the first sample of `out` is heard.
    fn run(&mut self, out: &mut [f32], now: u64, playback: u64) {
        for _ in 0..QUEUE_SIZE {
            let Ok(message) = self.messages.pop() else {
                break;
            };
            if now.saturating_sub(message.pressed_at) > TOO_LATE_NS {
                continue;
            }
            self.mixer.play();
            if let Some(delays) = &mut self.delays {
                let _ = delays.push(playback.saturating_sub(message.pressed_at));
            }
        }
        self.mixer.render(out, usize::from(CHANNELS));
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
        assert_no_alloc(|| callback.run(&mut out, NOW + 1, NOW + 5));
        assert!(out.iter().any(|sample| *sample != 0.0));
        assert_eq!(measured.pop(), Ok(5));
    }

    #[test]
    fn late_keys_are_dropped() {
        let (mut queue, mut measured, mut callback) = callback();
        queue.push(Play { pressed_at: NOW }).unwrap();
        let mut out = [0.0; 960];
        callback.run(&mut out, NOW + TOO_LATE_NS + 1, NOW + TOO_LATE_NS + 1);
        assert_eq!(out, [0.0; 960]);
        assert!(measured.pop().is_err());
    }
}
