use crate::limiter::Limiter;
use crate::{Hit, Switch};
use std::sync::Arc;

/// The most sounds that can play at the same time.
pub const MAX_VOICES: usize = 32;

/// The longest step that is limited across lanes: 100 ms.
const LONGEST_STEP: usize = crate::SAMPLE_RATE as usize / 10;

/// The lane that every sound continues in. See [`Mixer`].
const MAIN: usize = 0;

/// Mixes playing sounds. Once it is made, nothing here allocates, waits or panics,
/// so it is safe to use in the audio callback.
///
/// Each playing sound keeps its own switch, so choosing another one never cuts a sound
/// off. Someone else must also keep every switch until its last sound has ended.
/// Otherwise its memory would be freed in the audio callback, which takes too long.
///
/// Sound is made in steps. The main lane is written at the start of each step. A
/// sound that starts later in the step can't be added there any more, so it starts
/// in another lane and moves to the main lane for the next step. All lanes together
/// always sound exactly as if everything had been in the main lane.
#[derive(Debug)]
pub struct Mixer {
    voices: [Option<Voice>; MAX_VOICES],
    limiter: Limiter,
    /// The limiter as it was at the start of this step.
    limiter_before: Limiter,
    /// What all lanes together play in this step.
    step: Box<[Total]>,
}

#[derive(Debug)]
struct Voice {
    switch: Arc<Switch>,
    hit: Hit,
    position: f64,
    /// The last sample, after its high tones were made quieter.
    level: f32,
    lane: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct Total {
    before_limiter: f32,
    written: f32,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            voices: [const { None }; MAX_VOICES],
            limiter: Limiter::default(),
            limiter_before: Limiter::default(),
            step: vec![Total::default(); LONGEST_STEP].into(),
        }
    }
}

impl Mixer {
    /// Starts a sound at the next `render` of this lane. When all voices are busy,
    /// the one that has played the longest is replaced.
    pub fn play(&mut self, lane: usize, switch: Arc<Switch>, hit: Hit) {
        let played = |voice: &Option<Voice>| voice.as_ref().map_or(f64::INFINITY, |v| v.position);
        let voice = self
            .voices
            .iter_mut()
            .max_by(|a, b| played(a).total_cmp(&played(b)));
        if let Some(voice) = voice {
            *voice = Some(Voice {
                switch,
                hit,
                position: 0.0,
                level: 0.0,
                lane,
            });
        }
    }

    /// Lets sounds that started in this lane continue in the main lane.
    pub fn move_to_main(&mut self, lane: usize) {
        for voice in self.voices.iter_mut().flatten() {
            if voice.lane == lane {
                voice.lane = MAIN;
            }
        }
    }

    /// Fills `out` with the next part of this lane, the same on every channel.
    /// Render the main lane first in each step.
    pub fn render(&mut self, lane: usize, out: &mut [f32], channels: usize) {
        if lane == MAIN {
            self.step.fill(Total::default());
            self.limiter_before = self.limiter;
        }
        // The other lanes go through the whole step again, now with the new sounds,
        // and write only the difference.
        self.limiter = self.limiter_before;
        for (index, frame) in out.chunks_mut(channels.max(1)).enumerate() {
            let mix = self.next_sample(lane);
            let mut unused = Total::default();
            let total = self.step.get_mut(index).unwrap_or(&mut unused);
            total.before_limiter += mix;
            let level = self.limiter.next(total.before_limiter);
            frame.fill(level - total.written);
            total.written = level;
        }
        if self.is_silent() {
            self.limiter = Limiter::default();
        }
    }

    fn next_sample(&mut self, lane: usize) -> f32 {
        let mut mix = 0.0;
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            if voice.lane != lane {
                continue;
            }
            match voice.switch.sounds().get(voice.hit.sound) {
                Some(sound) if voice.position < sound.samples().len() as f64 => {
                    voice.level += (sound.at(voice.position) - voice.level) * voice.hit.tone;
                    mix += voice.level * voice.hit.volume;
                    // Never stands still, so every sound ends.
                    voice.position += f64::from(voice.hit.speed.max(0.1));
                }
                _ => *slot = None,
            }
        }
        mix
    }

    pub fn is_silent(&self) -> bool {
        self.voices.iter().all(Option::is_none)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sound;
    use crate::limiter::CEILING;

    const HIT: Hit = Hit {
        sound: 0,
        speed: 1.0,
        volume: 1.0,
        tone: 1.0,
    };

    fn switch(samples: &[f32]) -> Arc<Switch> {
        let sound = Sound::from_samples(samples.to_vec());
        Arc::new(Switch::simple(vec![sound], vec![]))
    }

    #[test]
    fn silent_until_a_key_is_pressed() {
        let mut out = [9.0; 8];
        Mixer::default().render(MAIN, &mut out, 2);
        assert_eq!(out, [0.0; 8]);
    }

    #[test]
    fn plays_once_on_every_channel_then_stops() {
        let (mut mixer, switch) = (Mixer::default(), switch(&[0.25, 0.5]));
        let mut out = [9.0; 8];
        mixer.play(MAIN, Arc::clone(&switch), HIT);
        mixer.render(MAIN, &mut out, 2);
        assert_eq!(out, [0.25, 0.25, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0]);
        assert!(mixer.is_silent());
    }

    #[test]
    fn a_new_key_does_not_cut_off_the_last_one() {
        let (mut mixer, switch) = (Mixer::default(), switch(&[0.25; 4]));
        let (mut first, mut second) = ([0.0; 2], [0.0; 4]);
        mixer.play(MAIN, Arc::clone(&switch), HIT);
        mixer.render(MAIN, &mut first, 1);
        mixer.play(MAIN, Arc::clone(&switch), HIT);
        mixer.render(MAIN, &mut second, 1);
        assert_eq!(second, [0.5, 0.5, 0.25, 0.25]);
    }

    #[test]
    fn another_switch_does_not_cut_off_the_last_sound() {
        let (first, second) = (switch(&[0.25; 3]), switch(&[0.5; 1]));
        let mut mixer = Mixer::default();
        let mut out = [0.0; 1];
        mixer.play(MAIN, Arc::clone(&first), HIT);
        mixer.render(MAIN, &mut out, 1);
        mixer.play(MAIN, Arc::clone(&second), HIT);
        let mut out = [0.0; 3];
        mixer.render(MAIN, &mut out, 1);
        assert_eq!(out, [0.75, 0.25, 0.0]);
        // Nothing holds on to a switch after its last sound.
        assert_eq!(
            (Arc::strong_count(&first), Arc::strong_count(&second)),
            (1, 1)
        );
    }

    #[test]
    fn volume_and_speed_change_the_sound() {
        let (mut mixer, switch) = (Mixer::default(), switch(&[0.4; 100]));
        let mut out = [0.0; 100];
        let hit = Hit {
            speed: 2.0,
            volume: 0.5,
            ..HIT
        };
        mixer.play(MAIN, Arc::clone(&switch), hit);
        mixer.render(MAIN, &mut out, 1);
        assert!(out[1..49].iter().all(|sample| (sample - 0.2).abs() < 1e-6));
        assert!(out[50..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn a_lower_tone_takes_away_only_high_tones() {
        let loudness = |wave: f32, tone: f32| {
            let samples: Vec<f32> = (0..4_800).map(|i| (i as f32 * wave).sin() * 0.5).collect();
            let mut mixer = Mixer::default();
            mixer.play(MAIN, switch(&samples), Hit { tone, ..HIT });
            let mut out = [0.0; 4_800];
            mixer.render(MAIN, &mut out, 1);
            out.iter().map(|sample| sample * sample).sum::<f32>().sqrt()
        };
        let hz = |hz: f32| std::f32::consts::TAU * hz / crate::SAMPLE_RATE as f32;
        assert!(loudness(hz(200.0), 0.5) > 0.98 * loudness(hz(200.0), 1.0));
        assert!(loudness(hz(12_000.0), 0.5) < 0.6 * loudness(hz(12_000.0), 1.0));
    }

    #[test]
    fn many_keys_at_once_stay_under_the_ceiling() {
        let (mut mixer, switch) = (Mixer::default(), switch(&[1.0, -1.0, 0.7]));
        for _ in 0..200 {
            mixer.play(MAIN, Arc::clone(&switch), HIT);
        }
        let mut out = [0.0; 3];
        mixer.render(MAIN, &mut out, 1);
        assert!(out.iter().all(|sample| sample.abs() <= CEILING));
        assert_eq!(out[..2], [CEILING, -CEILING]);
    }

    #[test]
    fn when_full_the_oldest_voice_is_replaced() {
        let (mut mixer, switch) = (Mixer::default(), switch(&[0.01; 100]));
        mixer.play(MAIN, Arc::clone(&switch), HIT);
        mixer.render(MAIN, &mut [0.0; 50], 1);
        for _ in 0..MAX_VOICES {
            mixer.play(MAIN, Arc::clone(&switch), HIT);
        }
        let mut voices = mixer.voices.iter().flatten();
        assert!(voices.all(|voice| voice.position == 0.0));
    }

    #[test]
    fn a_sound_waits_until_its_lane_was_played() {
        let (mut mixer, switch) = (Mixer::default(), switch(&[0.25, 0.5]));
        let mut out = [0.0; 1];
        mixer.play(1, Arc::clone(&switch), HIT);
        mixer.render(1, &mut out, 1);
        mixer.render(MAIN, &mut out, 1);
        assert_eq!(out, [0.0]);
        mixer.move_to_main(1);
        mixer.render(MAIN, &mut out, 1);
        assert_eq!(out, [0.5]);
    }

    /// Plays the same loud typing twice: all in the main lane, and with new sounds
    /// spread over three lanes. Both must sound the same.
    #[test]
    fn lanes_together_sound_like_one() {
        const STEP: usize = 64;
        let samples: Vec<f32> = (0..500).map(|i| (i as f32 * 0.3).sin() * 0.7).collect();
        let switch = switch(&samples);
        let (mut one, mut many) = (Mixer::default(), Mixer::default());
        for step in 0..40 {
            let hits = [0, 1, 2].map(|lane| Hit {
                speed: 0.97 + 0.01 * ((step + lane) % 7) as f32,
                volume: 0.8 + 0.1 * (step % 5) as f32,
                tone: 1.0 - 0.1 * lane as f32,
                ..HIT
            });
            let mut expected = [0.0; STEP];
            for hit in hits {
                one.play(MAIN, Arc::clone(&switch), hit);
            }
            one.render(MAIN, &mut expected, 1);

            let mut total = [0.0; STEP];
            many.move_to_main(1);
            many.move_to_main(2);
            for (lane, hit) in hits.into_iter().enumerate() {
                let mut out = [0.0; STEP];
                many.play(lane, Arc::clone(&switch), hit);
                many.render(lane, &mut out, 1);
                for (total, out) in total.iter_mut().zip(out) {
                    *total += out;
                }
            }
            for (total, expected) in total.iter().zip(expected) {
                assert!((total - expected).abs() < 1e-4, "{total} is not {expected}");
                assert!(total.abs() <= CEILING + 1e-4);
            }
        }
    }
}
