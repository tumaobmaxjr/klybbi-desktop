use crate::Sound;

/// The most sounds that can play at the same time.
pub const MAX_VOICES: usize = 32;

/// The output never goes over this level, however many keys are pressed.
///
/// This is a plain cut-off for now. Milestone 3 replaces it with a limiter.
pub const CEILING: f32 = 0.8;

/// The longest step that is kept under `CEILING` across lanes: 100 ms.
const LONGEST_STEP: usize = crate::SAMPLE_RATE as usize / 10;

/// The lane that every sound continues in. See [`Mixer`].
const MAIN: usize = 0;

/// Mixes playing sounds. After `new`, nothing here allocates, waits or panics,
/// so it is safe to use in the audio callback.
///
/// Sound is made in steps. The main lane is written at the start of each step. A
/// sound that starts later in the step can't be added there any more, so it starts
/// in another lane and moves to the main lane for the next step.
#[derive(Debug)]
pub struct Mixer {
    sound: Sound,
    voices: [Option<Voice>; MAX_VOICES],
    /// What all lanes together play in this step.
    total: Box<[f32]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Voice {
    position: usize,
    lane: usize,
}

impl Mixer {
    pub fn new(sound: Sound) -> Self {
        Self {
            sound,
            voices: [None; MAX_VOICES],
            total: vec![0.0; LONGEST_STEP].into(),
        }
    }

    /// Starts the sound at the next `render` of this lane. When all voices are busy,
    /// the one closest to its end is replaced.
    pub fn play(&mut self, lane: usize) {
        let voice = self
            .voices
            .iter_mut()
            .max_by_key(|voice| voice.map_or(usize::MAX, |voice| voice.position));
        if let Some(voice) = voice {
            *voice = Some(Voice { position: 0, lane });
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
            self.total.fill(0.0);
        }
        for (index, frame) in out.chunks_mut(channels.max(1)).enumerate() {
            let mut mix = 0.0;
            for slot in &mut self.voices {
                if let Some(voice) = slot
                    && voice.lane == lane
                {
                    if let Some(sample) = self.sound.samples().get(voice.position) {
                        mix += sample;
                        voice.position += 1;
                    } else {
                        *slot = None;
                    }
                }
            }
            let mut nothing = 0.0;
            let total = self.total.get_mut(index).unwrap_or(&mut nothing);
            let new_total = (*total + mix).clamp(-CEILING, CEILING);
            frame.fill(new_total - *total);
            *total = new_total;
        }
    }

    pub fn is_silent(&self) -> bool {
        self.voices.iter().all(Option::is_none)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn mixer(samples: &[i16]) -> Mixer {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: crate::SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
        for sample in samples {
            writer.write_sample(*sample).unwrap();
        }
        writer.finalize().unwrap();
        Mixer::new(Sound::from_wav(&bytes.into_inner()).unwrap())
    }

    #[test]
    fn silent_until_a_key_is_pressed() {
        let mut out = [9.0; 8];
        mixer(&[8_192; 4]).render(MAIN, &mut out, 2);
        assert_eq!(out, [0.0; 8]);
    }

    #[test]
    fn plays_once_on_every_channel_then_stops() {
        let mut mixer = mixer(&[8_192, 16_384]);
        let mut out = [9.0; 8];
        mixer.play(MAIN);
        mixer.render(MAIN, &mut out, 2);
        assert_eq!(out, [0.25, 0.25, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0]);
        assert!(mixer.is_silent());
    }

    #[test]
    fn a_new_key_does_not_cut_off_the_last_one() {
        let mut mixer = mixer(&[8_192; 4]);
        let (mut first, mut second) = ([0.0; 2], [0.0; 4]);
        mixer.play(MAIN);
        mixer.render(MAIN, &mut first, 1);
        mixer.play(MAIN);
        mixer.render(MAIN, &mut second, 1);
        assert_eq!(second, [0.5, 0.5, 0.25, 0.25]);
    }

    #[test]
    fn many_keys_at_once_stay_under_the_ceiling() {
        let mut mixer = mixer(&[32_767, -32_768, 32_767]);
        for _ in 0..200 {
            mixer.play(MAIN);
        }
        let mut out = [0.0; 3];
        mixer.render(MAIN, &mut out, 1);
        assert_eq!(out, [CEILING, -CEILING, CEILING]);
    }

    #[test]
    fn when_full_the_voice_closest_to_its_end_is_replaced() {
        let mut mixer = mixer(&[327; 100]);
        mixer.play(MAIN);
        mixer.render(MAIN, &mut [0.0; 50], 1);
        for _ in 0..MAX_VOICES {
            mixer.play(MAIN);
        }
        assert!(
            mixer
                .voices
                .iter()
                .flatten()
                .all(|voice| voice.position == 0)
        );
    }

    #[test]
    fn a_sound_that_starts_in_another_lane_continues_without_a_break() {
        let samples = [1_000, 2_000, 3_000, 4_000, 5_000, 6_000];
        let mut expected = [0.0; 6];
        let mut normal = mixer(&samples);
        normal.play(MAIN);
        normal.render(MAIN, &mut expected, 1);

        let mut mixer = mixer(&samples);
        let (mut main, mut late, mut next) = ([0.0; 2], [0.0; 2], [0.0; 4]);
        mixer.render(MAIN, &mut main, 1);
        mixer.play(1);
        mixer.render(1, &mut late, 1);
        mixer.move_to_main(1);
        mixer.render(MAIN, &mut next, 1);
        assert_eq!(main, [0.0; 2]);
        assert_eq!([&late[..], &next[..]].concat(), expected);
    }

    #[test]
    fn a_sound_waits_until_its_lane_was_played() {
        let mut mixer = mixer(&[8_192, 16_384]);
        let mut out = [0.0; 1];
        mixer.play(1);
        mixer.render(1, &mut out, 1);
        mixer.render(MAIN, &mut out, 1);
        assert_eq!(out, [0.0]);
        mixer.move_to_main(1);
        mixer.render(MAIN, &mut out, 1);
        assert_eq!(out, [0.5]);
    }

    #[test]
    fn all_lanes_together_stay_under_the_ceiling() {
        let mut mixer = mixer(&[20_000, -20_000]);
        let mut total = [0.0_f32; 2];
        for lane in 0..3 {
            let mut out = [0.0; 2];
            mixer.play(lane);
            mixer.render(lane, &mut out, 1);
            total = [total[0] + out[0], total[1] + out[1]];
        }
        assert!((total[0] - CEILING).abs() < 1e-6 && (total[1] + CEILING).abs() < 1e-6);
    }
}
