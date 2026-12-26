//! Makes the sounds of a designed switch from nothing but numbers.
//!
//! A key press is a short knock that makes many small parts ring: the plate and keycap,
//! the case below, the desk, and the spring. Each part is a "mode": a pitch that fades out.
//!
//! The same design must give exactly the same samples in the app and in the browser. So
//! this file uses only plain arithmetic and `libm`, never `sin` or `exp` from the standard
//! library, because those differ a little between systems.

use crate::{Design, SAMPLE_RATE};
use std::f64::consts::TAU;

const RATE: f64 = SAMPLE_RATE as f64;
const MS: f64 = 0.001;
/// No sound is longer than this.
const LONGEST: f64 = 0.4;
/// The knock itself. After this, everything only rings.
const KNOCK: f64 = 14.0 * MS;
const FADE_OUT: f64 = 6.0 * MS;
/// How loud a normal press is, measured the way ears hear it. About the same as Custard.
const LOUDNESS: f64 = 1.95;
/// Many keys together must stay clean, so no single sound goes over this.
const LOUDEST_PEAK: f64 = 0.6;

/// How a key differs from a normal one. A wide key is deeper and louder, for example.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Movement {
    pub pitch: f64,
    pub loudness: f64,
    pub length: f64,
    /// The metal wire under wide keys, which rattles a little.
    pub wire: f64,
    pub release: bool,
}

pub(crate) const PRESS: Movement = Movement {
    pitch: 1.0,
    loudness: 1.0,
    length: 1.0,
    wire: 0.0,
    release: false,
};

pub(crate) const RELEASE: Movement = Movement {
    pitch: 1.18,
    loudness: 0.55,
    length: 0.8,
    wire: 0.0,
    release: true,
};

/// One ringing part.
#[derive(Debug, Clone, Copy)]
struct Mode {
    pitch: f64,
    level: f64,
    /// Seconds until it has faded to about a third.
    fade: f64,
}

/// `take` makes recordings of the same key a little different, as in real life.
pub(crate) fn sound(design: &Design, movement: Movement, take: u32) -> Vec<i16> {
    let part = |value: u8| f64::from(value) / 100.0;
    let depth = part(design.depth);
    let click = part(design.click);
    let body = part(design.body);
    let spring = part(design.spring);
    let softness = part(design.softness);
    let length = between_log(0.5, 2.1, part(design.length)) * movement.length;

    let mut random = Random(0x5EED_0000 + u64::from(take) + u64::from(movement.release) * 100);
    let center = between_log(3_700.0, 880.0, depth) * movement.pitch;
    let mut modes = plate(center, length, softness, &mut random);
    modes.extend(desk(depth, length, movement));
    modes.extend(case(depth, body, length, movement.pitch));

    let mut samples = vec![0.0; (LONGEST * RATE) as usize];
    // The click of a clicky switch comes just before the key reaches the bottom.
    let bottom = 2.6 * MS * click;
    ring(
        &mut samples,
        &modes,
        &knock(bottom, softness, movement, &mut random),
    );
    if spring > 0.0 {
        let strike = tick(bottom, 0.12 * MS, 1.0);
        ring(
            &mut samples,
            &spring_modes(depth, spring, length, softness, movement),
            &strike,
        );
    }
    if click > 0.0 {
        let strength = click * if movement.release { 0.8 } else { 1.0 };
        let mut strike = tick(0.0, 0.07 * MS, strength);
        add(&mut strike, &tick(1.15 * MS, 0.09 * MS, -0.6 * strength));
        ring(&mut samples, &click_modes(softness, &mut random), &strike);
    }
    finish(
        samples,
        movement.loudness * (1.0 - 0.4 * softness * softness),
    )
}

/// The plate and the keycap: many pitches close together around one center. This is the
/// character of the switch.
fn plate(center: f64, length: f64, softness: f64, random: &mut Random) -> Vec<Mode> {
    const COUNT: u32 = 26;
    // The same parts for every take, so it stays the same keyboard.
    let mut parts = Random(0x00C0_FFEE);
    (0..COUNT)
        .map(|index| {
            let ratio = between_log(0.36, 3.3, f64::from(index) / f64::from(COUNT - 1));
            let ratio = ratio * (1.0 + 0.07 * parts.next());
            let away = libm::log(ratio) / if ratio < 1.0 { 0.46 } else { 0.72 };
            let level = libm::exp(-away * away) * (0.75 + 0.25 * parts.next());
            // Some parts first move up, others down, so they don't all peak together. If both
            // were equally strong, they could cancel out at the start and peak too late.
            let level = if parts.next() > 0.0 {
                level
            } else {
                -0.8 * level
            };
            let muffled = libm::exp(-1.5 * softness * (ratio - 0.6).max(0.0));
            Mode {
                pitch: center * ratio * (1.0 + 0.012 * random.next()),
                level: level * muffled * (1.0 + 0.25 * random.next()),
                fade: 3.0 * MS * length * (1.0 - 0.35 * softness) / libm::sqrt(ratio),
            }
        })
        .collect()
}

/// The deep thump of the desk below.
fn desk(depth: f64, length: f64, movement: Movement) -> [Mode; 3] {
    let level = (0.018 + 0.05 * depth) * if movement.release { 0.6 } else { 1.0 };
    [(88.0, 0.8, 26.0), (127.0, 1.0, 21.0), (171.0, 0.6, 15.0)].map(|(pitch, part, fade)| Mode {
        pitch: pitch * (1.1 - 0.2 * depth),
        level: level * part,
        fade: fade * MS * (0.6 + 0.4 * length),
    })
}

/// The hollow room inside the case.
fn case(depth: f64, body: f64, length: f64, pitch: f64) -> [Mode; 6] {
    let level = 0.02 + 0.4 * body * body;
    [
        (232.0, 0.7, 17.0),
        (318.0, 1.0, 15.0),
        (447.0, 0.9, 12.0),
        (596.0, 0.8, 10.0),
        (781.0, 0.55, 8.0),
        (1_040.0, 0.35, 6.0),
    ]
    .map(|(low, part, fade)| Mode {
        pitch: low * (1.25 - 0.4 * depth) * pitch,
        level: level * part,
        fade: fade * MS * length * (0.6 + 0.6 * body),
    })
}

/// The spring keeps singing after everything else is quiet. Two pitches close together
/// make it shimmer.
fn spring_modes(
    depth: f64,
    spring: f64,
    length: f64,
    softness: f64,
    movement: Movement,
) -> Vec<Mode> {
    let release = if movement.release { 1.3 } else { 1.0 };
    // Cushions calm the spring too. Otherwise it would drown the soft hit.
    let level = 0.11 * spring * libm::sqrt(spring) * release * (1.0 - 0.7 * softness);
    [
        (2_710.0, 0.8, 60.0),
        (4_130.0, 1.0, 52.0),
        (5_460.0, 0.55, 40.0),
        (7_240.0, 0.3, 28.0),
    ]
    .into_iter()
    .flat_map(|(pitch, part, fade)| {
        [1.0, 1.0043].map(|shimmer| Mode {
            pitch: pitch * shimmer * (1.12 - 0.24 * depth),
            level: level * part * 0.5,
            fade: fade * MS * (0.4 + 0.4 * length),
        })
    })
    .collect()
}

fn click_modes(softness: f64, random: &mut Random) -> [Mode; 5] {
    [
        (3_350.0, 0.5, 2.6),
        (4_480.0, 1.0, 2.2),
        (5_920.0, 0.9, 1.7),
        (7_650.0, 0.6, 1.3),
        (9_800.0, 0.4, 0.9),
    ]
    .map(|(pitch, part, fade)| Mode {
        pitch: pitch * (1.0 + 0.01 * random.next()),
        level: 1.9 * part * (1.0 - 0.6 * softness),
        fade: fade * MS,
    })
}

/// What makes everything ring: a hit, and the rough noise of two parts touching.
fn knock(start: f64, softness: f64, movement: Movement, random: &mut Random) -> Vec<f64> {
    let contact = between_log(0.10, 0.42, softness) * MS;
    let mut knock = tick(start, contact, 1.0);
    // Keys never land perfectly flat, so there are a few smaller hits right after. A
    // cushioned key lands almost only once.
    let uneven = 1.0 - 0.8 * softness;
    for (time, level) in [(0.45, -0.4), (1.1, 0.25), (1.9, -0.15), (2.9, 0.08)] {
        let time = time * (1.0 + 0.2 * random.next()) * MS;
        add(
            &mut knock,
            &tick(start + time, contact * 1.2, level * uneven),
        );
    }
    for (time, level) in [(4.2, 0.3), (6.9, 0.2), (9.5, 0.12)] {
        add(
            &mut knock,
            &tick(start + time * MS, 0.1 * MS, level * movement.wire),
        );
    }

    let roughness = 0.16 * (1.0 - 0.75 * softness);
    let smoothing = 1.0 - libm::exp(-TAU * between_log(13_000.0, 2_400.0, softness) / RATE);
    let mut smooth = 0.0;
    let first = (start * RATE) as usize;
    for (index, sample) in knock.iter_mut().enumerate().skip(first) {
        let time = index as f64 / RATE - start;
        smooth += smoothing * (random.next() - smooth);
        *sample += roughness * smooth * libm::exp(-time / (1.1 * MS));
    }
    knock
}

/// One smooth, short hit.
fn tick(start: f64, width: f64, level: f64) -> Vec<f64> {
    let samples = (width * RATE).max(2.0);
    (0..(KNOCK * RATE) as usize)
        .map(|index| {
            let place = (index as f64 - start * RATE) / samples;
            if (0.0..1.0).contains(&place) {
                level * (1.0 - libm::cos(TAU * place)) / samples
            } else {
                0.0
            }
        })
        .collect()
}

fn add(to: &mut [f64], from: &[f64]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to += from;
    }
}

/// How many modes ring at the same time. The processor can work on them side by side,
/// which is about twice as fast as one after the other.
const TOGETHER: usize = 4;

/// Lets each mode ring after the knock, and adds it to the samples.
fn ring(samples: &mut [f64], modes: &[Mode], knock: &[f64]) {
    for modes in modes.chunks(TOGETHER) {
        let mut level = [0.0; TOGETHER];
        let mut first = [0.0; TOGETHER];
        let mut second = [0.0; TOGETHER];
        let mut end = 0;
        for (index, mode) in modes.iter().enumerate() {
            // A pitch this high can't be stored at our sample rate.
            if mode.pitch >= RATE * 0.45 {
                continue;
            }
            let turn = TAU * mode.pitch / RATE;
            let fade = libm::exp(-1.0 / (mode.fade * RATE));
            level[index] = mode.level * libm::sin(turn);
            first[index] = 2.0 * fade * libm::cos(turn);
            second[index] = -fade * fade;
            // Stops when it is far too quiet to hear, which saves most of the work.
            let audible = mode.fade * libm::log(1.0 + mode.level.abs() * 8_000.0);
            end = end.max(knock.len() + (audible * RATE) as usize);
        }

        let mut last = [0.0; TOGETHER];
        let mut before = [0.0; TOGETHER];
        let hits = knock.iter().copied().chain(std::iter::repeat(0.0));
        for (sample, hit) in samples.iter_mut().take(end).zip(hits) {
            let mut sum = 0.0;
            for mode in 0..TOGETHER {
                let next =
                    level[mode] * hit + first[mode] * last[mode] + second[mode] * before[mode];
                before[mode] = last[mode];
                last[mode] = next;
                sum += next;
            }
            *sample += sum;
        }
    }
}

/// Sets the volume, cuts the silence at the end and fades out, so nothing pops.
fn finish(mut samples: Vec<f64>, loudness: f64) -> Vec<i16> {
    remove_rumble(&mut samples);
    let peak = samples.iter().fold(0.0_f64, |peak, s| peak.max(s.abs()));
    let wanted = LOUDNESS * loudness / heard(&samples).max(1e-9);
    let volume = wanted.min(LOUDEST_PEAK / peak.max(1e-9));

    let quiet = peak * 0.0012;
    let end = samples.iter().rposition(|s| s.abs() > quiet).unwrap_or(0);
    let fade = (FADE_OUT * RATE) as usize;
    samples.truncate((end + fade).max(fade));
    let length = samples.len();
    samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let left = ((length - 1 - index) as f64 / fade as f64).min(1.0);
            // Never outside the range, because the peak is limited above.
            (sample * volume * left * 32_767.0).round() as i16
        })
        .collect()
}

/// Small speakers can't play the lowest tones, and they would only use up volume.
fn remove_rumble(samples: &mut [f64]) {
    let smoothing = 1.0 - libm::exp(-TAU * 70.0 / RATE);
    let mut low = 0.0;
    for sample in samples {
        low += smoothing * (*sample - low);
        *sample -= low;
    }
}

/// How loud it sounds. Ears hardly notice deep tones, so they count less.
fn heard(samples: &[f64]) -> f64 {
    let smoothing = 1.0 - libm::exp(-TAU * 700.0 / RATE);
    let (mut low, mut energy) = (0.0, 0.0);
    for sample in samples {
        low += smoothing * (sample - low);
        energy += (sample - low) * (sample - low);
    }
    libm::sqrt(energy)
}

/// Moves evenly for the ear: every step changes the value by the same factor.
fn between_log(from: f64, to: f64, place: f64) -> f64 {
    from * libm::pow(to / from, place)
}

/// SplitMix64, the same numbers every time.
struct Random(u64);

impl Random {
    /// From -1 to 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^= value >> 31;
        (value >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
    }
}
