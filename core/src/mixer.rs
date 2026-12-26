use crate::Sound;

/// The most sounds that can play at the same time.
pub const MAX_VOICES: usize = 32;

/// The output never goes over this level, however many keys are pressed.
///
/// This is a plain cut-off for now. Milestone 3 replaces it with a limiter.
pub const CEILING: f32 = 0.8;

/// Mixes playing sounds. After `new`, nothing here allocates, waits or panics,
/// so it is safe to use in the audio callback.
#[derive(Debug)]
pub struct Mixer {
    sound: Sound,
    /// How far each voice has played. `None` is a free voice.
    voices: [Option<usize>; MAX_VOICES],
}

impl Mixer {
    pub fn new(sound: Sound) -> Self {
        Self {
            sound,
            voices: [None; MAX_VOICES],
        }
    }

    /// Starts the sound at the next `render`. When all voices are busy, the one
    /// closest to its end is replaced.
    pub fn play(&mut self) {
        let voice = self
            .voices
            .iter_mut()
            .max_by_key(|voice| voice.unwrap_or(usize::MAX));
        if let Some(voice) = voice {
            *voice = Some(0);
        }
    }

    /// Fills `out` with the next part of the mix, the same on every channel.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        for frame in out.chunks_mut(channels.max(1)) {
            let mut mix = 0.0;
            for voice in &mut self.voices {
                if let Some(position) = voice {
                    if let Some(sample) = self.sound.samples().get(*position) {
                        mix += sample;
                        *position += 1;
                    } else {
                        *voice = None;
                    }
                }
            }
            frame.fill(mix.clamp(-CEILING, CEILING));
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
        mixer(&[8_192; 4]).render(&mut out, 2);
        assert_eq!(out, [0.0; 8]);
    }

    #[test]
    fn plays_once_on_every_channel_then_stops() {
        let mut mixer = mixer(&[8_192, 16_384]);
        let mut out = [9.0; 8];
        mixer.play();
        mixer.render(&mut out, 2);
        assert_eq!(out, [0.25, 0.25, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0]);
        assert!(mixer.is_silent());
    }

    #[test]
    fn a_new_key_does_not_cut_off_the_last_one() {
        let mut mixer = mixer(&[8_192; 4]);
        let (mut first, mut second) = ([0.0; 2], [0.0; 4]);
        mixer.play();
        mixer.render(&mut first, 1);
        mixer.play();
        mixer.render(&mut second, 1);
        assert_eq!(second, [0.5, 0.5, 0.25, 0.25]);
    }

    #[test]
    fn many_keys_at_once_stay_under_the_ceiling() {
        let mut mixer = mixer(&[32_767, -32_768, 32_767]);
        for _ in 0..200 {
            mixer.play();
        }
        let mut out = [0.0; 3];
        mixer.render(&mut out, 1);
        assert_eq!(out, [CEILING, -CEILING, CEILING]);
    }

    #[test]
    fn when_full_the_voice_closest_to_its_end_is_replaced() {
        let mut mixer = mixer(&[327; 100]);
        mixer.play();
        mixer.render(&mut [0.0; 50], 1);
        for _ in 0..MAX_VOICES {
            mixer.play();
        }
        assert!(mixer.voices.iter().all(|voice| *voice == Some(0)));
    }
}
