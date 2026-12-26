use std::fmt;
use std::io::Cursor;

/// Every sound and the output stream use this rate.
pub const SAMPLE_RATE: u32 = 48_000;

/// One short recording, fully loaded into memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    samples: Box<[f32]>,
}

#[derive(Debug)]
pub enum SoundError {
    /// The file isn't a readable WAV.
    Unreadable(hound::Error),
    /// The WAV is fine, but not 48 kHz, 16-bit, mono.
    WrongFormat(hound::WavSpec),
    Empty,
}

impl Sound {
    /// Reads a WAV in the profile format: 48 kHz, 16-bit, mono.
    pub fn from_wav(bytes: &[u8]) -> Result<Self, SoundError> {
        let reader = hound::WavReader::new(Cursor::new(bytes)).map_err(SoundError::Unreadable)?;
        let spec = reader.spec();
        let expected = hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        if spec != expected {
            return Err(SoundError::WrongFormat(spec));
        }
        let samples = reader
            .into_samples::<i16>()
            .map(|sample| sample.map(|value| f32::from(value) / 32_768.0))
            .collect::<Result<Box<[f32]>, _>>()
            .map_err(SoundError::Unreadable)?;
        if samples.is_empty() {
            return Err(SoundError::Empty);
        }
        Ok(Self { samples })
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "this WAV file can't be read: {error}"),
            Self::WrongFormat(spec) => write!(
                f,
                "expected 48000 Hz, 16-bit, mono, but got {} Hz, {}-bit, {} channel(s)",
                spec.sample_rate, spec.bits_per_sample, spec.channels
            ),
            Self::Empty => write!(f, "this WAV file has no sound in it"),
        }
    }
}

impl std::error::Error for SoundError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
        for sample in samples {
            writer.write_sample(*sample).unwrap();
        }
        writer.finalize().unwrap();
        bytes.into_inner()
    }

    #[test]
    fn reads_the_profile_format() {
        let sound = Sound::from_wav(&wav(48_000, 1, &[0, 16_384, -32_768])).unwrap();
        assert_eq!(sound.samples(), [0.0, 0.5, -1.0]);
    }

    #[test]
    fn refuses_other_formats() {
        for bytes in [wav(44_100, 1, &[1]), wav(48_000, 2, &[1, 1])] {
            assert!(matches!(
                Sound::from_wav(&bytes),
                Err(SoundError::WrongFormat(_))
            ));
        }
    }

    #[test]
    fn refuses_empty_and_broken_files() {
        assert!(matches!(
            Sound::from_wav(&wav(48_000, 1, &[])),
            Err(SoundError::Empty)
        ));
        assert!(Sound::from_wav(b"not a wav").is_err());
        let whole = wav(48_000, 1, &[1; 100]);
        assert!(Sound::from_wav(&whole[..whole.len() - 51]).is_err());
    }

    #[test]
    fn built_in_sound_starts_right_away_and_leaves_headroom() {
        let sound = Sound::from_wav(include_bytes!(
            "../../profiles/custard/sounds/key_down_1.wav"
        ))
        .unwrap();
        let peak = sound.samples().iter().fold(0.0_f32, |p, s| p.max(s.abs()));
        assert!((0.45..=0.51).contains(&peak), "peak is {peak}");
        let one_ms = SAMPLE_RATE as usize / 1000;
        assert!(
            sound.samples()[..one_ms]
                .iter()
                .any(|s| s.abs() > peak / 2.0)
        );
    }
}
