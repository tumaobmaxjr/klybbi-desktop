/// The output never goes over this level, however many keys are pressed.
pub const CEILING: f32 = 0.8;

/// How much the measured level falls with each sample: to about a third in 80 ms.
const FALL: f32 = 0.999_74;

/// Turns the sound down when it gets too loud, and slowly back up afterwards.
///
/// It reacts at once and doesn't look ahead, so it adds no delay.
#[derive(Debug, Clone, Copy, Default)]
pub struct Limiter {
    level: f32,
}

impl Limiter {
    pub fn next(&mut self, sample: f32) -> f32 {
        self.level = sample.abs().max(self.level * FALL);
        if self.level > CEILING {
            (sample * (CEILING / self.level)).clamp(-CEILING, CEILING)
        } else {
            sample
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_normal_sound_alone() {
        let mut limiter = Limiter::default();
        for sample in [0.0, 0.5, -0.79, 0.1] {
            assert_eq!(limiter.next(sample), sample);
        }
    }

    #[test]
    fn never_goes_over_the_ceiling() {
        let mut limiter = Limiter::default();
        for index in 0..10_000_u32 {
            let sample = (index as f32 * 0.7).sin() * 30.0;
            assert!(limiter.next(sample).abs() <= CEILING);
        }
    }

    #[test]
    fn comes_back_to_normal() {
        let mut limiter = Limiter::default();
        limiter.next(8.0);
        assert!(limiter.next(0.5) < 0.1);
        for _ in 0..48_000 {
            limiter.next(0.0);
        }
        assert_eq!(limiter.next(0.5), 0.5);
    }
}
