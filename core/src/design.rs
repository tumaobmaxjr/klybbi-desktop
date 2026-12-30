//! Sounds that people design with sliders. The rules are in `profile-spec/DESIGN.md`.

use crate::synth::{Movement, PRESS, RELEASE, sound};
use crate::zip_writer::ZipWriter;
use crate::{Category, SAMPLE_RATE};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

/// A design must always sound the same, also years later. If its sound has to change,
/// add a new version and keep this one.
pub const DESIGN_VERSION: u32 = 1;

/// The largest value of each slider. The smallest is 0.
pub const LARGEST_VALUE: u8 = 100;

/// The six sliders, each from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Design {
    /// Light and high, to deep and low.
    pub depth: u8,
    /// Smooth, to a sharp click.
    pub click: u8,
    /// Solid, to a hollow case.
    pub body: u8,
    /// None, to a metallic ping.
    pub spring: u8,
    /// Short and tight, to long and soft.
    pub length: u8,
    /// Hard plastic, to cushioned.
    pub softness: u8,
}

/// Five designs to start from, one for each sound group.
pub const STARTING_POINTS: [(Category, Design); 5] = [
    (Category::Creamy, design([45, 0, 25, 4, 45, 38])),
    (Category::Thocky, design([80, 0, 62, 3, 58, 45])),
    (Category::Clacky, design([18, 0, 30, 10, 40, 4])),
    (Category::Clicky, design([35, 78, 25, 14, 42, 10])),
    (Category::Quiet, design([68, 0, 12, 0, 18, 92])),
];

/// "Surprise me" picks each value from this range, so the result still sounds good.
pub const SURPRISE: [(u8, u8); 6] = [(5, 95), (0, 80), (0, 80), (0, 35), (15, 80), (0, 85)];

const fn design([depth, click, body, spring, length, softness]: [u8; 6]) -> Design {
    Design {
        depth,
        click,
        body,
        spring,
        length,
        softness,
    }
}

impl Design {
    /// Values in the order of the sliders. `None` if one is over 100, or if this app is
    /// too old for the version.
    pub fn new(version: u32, values: [u32; 6]) -> Option<Self> {
        let allowed = values.iter().all(|value| *value <= LARGEST_VALUE.into());
        (version == DESIGN_VERSION && allowed).then(|| design(values.map(|value| value as u8)))
    }

    /// In the order of the sliders.
    pub fn values(self) -> [u8; 6] {
        [
            self.depth,
            self.click,
            self.body,
            self.spring,
            self.length,
            self.softness,
        ]
    }

    /// The sound group that is closest, for the color. A click is heard above everything
    /// else, so it counts double. The website does the same.
    pub fn category(self) -> Category {
        let distance = |start: Design| -> i32 {
            let sliders = self.values().into_iter().zip(start.values());
            let apart = sliders.enumerate().map(|(slider, (here, there))| {
                let weight = if slider == 1 { 2 } else { 1 };
                (weight * (i32::from(here) - i32::from(there))).pow(2)
            });
            apart.sum()
        };
        let starts = STARTING_POINTS.into_iter();
        let closest = starts.min_by_key(|(_, start)| distance(*start));
        closest.map_or(Category::Quiet, |(category, _)| category)
    }

    /// Reads the `[design]` of a sound pack. `None` if something is wrong with it, or if this
    /// app is too old for it.
    #[cfg(feature = "packs")]
    pub(crate) fn from_toml(sliders: toml::Value) -> Option<Self> {
        let sliders: Sliders = sliders.try_into().ok()?;
        let values = [
            sliders.depth,
            sliders.click,
            sliders.body,
            sliders.spring,
            sliders.length,
            sliders.softness,
        ];
        Self::new(sliders.version, values)
    }

    /// One number for all its sounds, to prove that they never change.
    pub fn checksum(self) -> u32 {
        let mut all = crc32fast::Hasher::new();
        for (_, samples) in self.sounds() {
            all.update(&wav(&samples));
        }
        all.finalize()
    }

    /// Makes a complete sound pack, with sounds for wide keys and for letting go.
    ///
    /// The pack is only valid if `name` and `author` follow the rules in `FORMAT.md`.
    pub fn to_zip(self, name: &str, author: &str) -> Vec<u8> {
        let mut zip = ZipWriter::default();
        let [depth, click, body, spring, length, softness] = self.values().map(u32::from);
        let profile = Profile {
            format_version: crate::FORMAT_VERSION,
            name,
            author,
            license: "CC0",
            description: "Designed in Klybbi.",
            category: self.category(),
            design: Sliders {
                version: DESIGN_VERSION,
                depth,
                click,
                body,
                spring,
                length,
                softness,
            },
            default: Keys::new("key", 5, 3),
            keys: Special {
                space: Keys::new("space", 2, 1),
                enter: Keys::new("enter", 2, 1),
                numpad_enter: Keys::new("enter", 2, 1),
                backspace: Keys::new("backspace", 2, 1),
            },
        };
        let text = toml::to_string(&profile).expect("plain texts and lists fit in TOML");
        zip.add("profile.toml", text.as_bytes());
        for (file, samples) in self.sounds() {
            zip.add(&format!("sounds/{file}"), &wav(&samples));
        }
        zip.finish()
    }

    /// All sounds with their file names.
    fn sounds(self) -> impl Iterator<Item = (String, Vec<i16>)> {
        KEYS.into_iter()
            .flat_map(move |(key, presses, releases, change)| {
                [("down", presses, PRESS), ("up", releases, RELEASE)]
                    .into_iter()
                    .flat_map(move |(motion, takes, movement)| {
                        (1..=takes).map(move |take| {
                            let samples = sound(&self, change(movement), take);
                            (format!("{key}_{motion}_{take}.wav"), samples)
                        })
                    })
            })
    }
}

/// How many recordings each key gets, and how it differs from a normal key.
type Key = (&'static str, u32, u32, fn(Movement) -> Movement);

const KEYS: [Key; 4] = [
    ("key", 5, 3, |movement| movement),
    ("space", 2, 1, |movement| wide(movement, 0.74, 1.25, 1.0)),
    ("enter", 2, 1, |movement| wide(movement, 0.84, 1.15, 0.7)),
    ("backspace", 2, 1, |movement| wide(movement, 0.9, 1.1, 0.6)),
];

/// Wide keys are heavier: deeper, louder and a little longer.
fn wide(movement: Movement, pitch: f64, loudness: f64, wire: f64) -> Movement {
    Movement {
        pitch: movement.pitch * pitch,
        loudness: movement.loudness * loudness,
        length: movement.length * 1.15,
        wire,
        ..movement
    }
}

#[derive(Serialize)]
struct Profile<'a> {
    format_version: i64,
    name: &'a str,
    author: &'a str,
    license: &'a str,
    description: &'a str,
    category: Category,
    design: Sliders,
    default: Keys,
    keys: Special,
}

/// With these, the sound can be changed again.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sliders {
    version: u32,
    depth: u32,
    click: u32,
    body: u32,
    spring: u32,
    length: u32,
    softness: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Special {
    space: Keys,
    enter: Keys,
    numpad_enter: Keys,
    backspace: Keys,
}

#[derive(Serialize)]
struct Keys {
    down: Vec<String>,
    up: Vec<String>,
}

impl Keys {
    fn new(key: &str, presses: u32, releases: u32) -> Self {
        let files = |motion, count| {
            (1..=count)
                .map(|take| format!("{key}_{motion}_{take}.wav"))
                .collect()
        };
        Self {
            down: files("down", presses),
            up: files("up", releases),
        }
    }
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).expect("memory can be written");
    for sample in samples {
        writer.write_sample(*sample).expect("memory can be written");
    }
    writer.finalize().expect("memory can be written");
    bytes.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Key, Motion, Profile};
    use serde_json::Value;

    /// Both ends of all sliders in every combination, and some in between.
    fn many() -> Vec<Design> {
        let ends =
            (0..64_u32).map(|bits| [0, 1, 2, 3, 4, 5].map(|slider| ((bits >> slider) & 1) * 100));
        let mut place = 0;
        let between = (0..24).map(|_| {
            [0; 6].map(|_| {
                place = (place * 37 + 41) % 101;
                place
            })
        });
        ends.chain(between)
            .map(|values| Design::new(DESIGN_VERSION, values).unwrap())
            .collect()
    }

    fn one(design: Design, file: &str) -> Vec<f64> {
        let mut sounds = design.sounds();
        let (_, samples) = sounds.find(|(name, _)| name == file).unwrap();
        samples.into_iter().map(f64::from).collect()
    }

    /// The first press with one slider moved and the others in the middle.
    fn moved(slider: usize, value: u32) -> Vec<f64> {
        let mut values = [50, 0, 30, 0, 50, 30];
        values[slider] = value;
        one(
            Design::new(DESIGN_VERSION, values).unwrap(),
            "key_down_1.wav",
        )
    }

    fn energy(samples: &[f64]) -> f64 {
        samples.iter().map(|sample| sample * sample).sum()
    }

    /// Which part of the sound is above this pitch, from 0 to 1.
    fn above(samples: &[f64], pitch: f64) -> f64 {
        let smoothing = 1.0 - libm::exp(-std::f64::consts::TAU * pitch / 48_000.0);
        let mut low = 0.0;
        let high = samples.iter().map(|sample| {
            low += smoothing * (sample - low);
            sample - low
        });
        energy(&high.collect::<Vec<_>>()) / energy(samples)
    }

    /// Which part of the sound is left after this many milliseconds, from 0 to 1.
    fn left_after(samples: &[f64], ms: usize) -> f64 {
        energy(samples.get(ms * 48..).unwrap_or_default()) / energy(samples)
    }

    #[test]
    fn every_design_starts_right_away_and_ends_without_a_pop() {
        for design in many() {
            for (file, samples) in design.sounds() {
                let about = format!("{:?} {file}", design.values());
                let loudest = |samples: &[i16]| samples.iter().map(|s| s.unsigned_abs()).max();
                let peak = loudest(&samples).unwrap();
                let ms_until = |level| {
                    let first = samples.iter().position(|s| s.unsigned_abs() >= level);
                    first.unwrap() as f64 / 48.0
                };
                assert!(peak <= 19_661, "{about} is too loud: {peak}");
                assert!(peak >= 2_600, "{about} is too soft: {peak}");
                assert!(ms_until(peak / 10) <= 0.25, "{about} starts late");
                assert!(ms_until(peak / 2) <= 1.0, "{about} starts slowly");

                let end = loudest(&samples[samples.len() - 480..]).unwrap();
                assert_eq!(samples.last(), Some(&0), "{about}");
                assert!(end <= peak / 25, "{about} is cut off: {end} of {peak}");
            }
        }
    }

    #[test]
    fn a_design_is_a_sound_pack_that_the_app_can_read() {
        for (category, design) in STARTING_POINTS {
            let pack = Profile::from_zip(&design.to_zip("Name \"1\" \\ é", "Me")).unwrap();
            assert_eq!(
                (pack.name.as_str(), pack.author.as_str()),
                ("Name \"1\" \\ é", "Me")
            );
            assert!(pack.notes.is_empty(), "{category:?}: {:?}", pack.notes);
            assert_eq!((pack.category, pack.design), (Some(category), Some(design)));
            assert!(pack.is_only_its_design());
            let count = |key, motion| pack.switch.choice(Key::from_name(key), motion).sounds.len();
            for (key, down, up) in [
                ("KeyA", 5, 3),
                ("Space", 2, 1),
                ("Enter", 2, 1),
                ("Backspace", 2, 1),
            ] {
                assert_eq!(
                    (count(key, Motion::Down), count(key, Motion::Up)),
                    (down, up),
                    "{key}"
                );
            }
            let from_pack = pack
                .switch
                .sounds()
                .iter()
                .map(|sound| sound.samples().len());
            let made = design.sounds().map(|(_, samples)| samples.len());
            assert_eq!(from_pack.sum::<usize>(), made.sum::<usize>());
        }
    }

    #[test]
    fn a_pack_with_anything_else_in_it_is_more_than_its_design() {
        let design = STARTING_POINTS[0].1;
        let zip = design.to_zip("Name", "Me");
        let pack = || Profile::from_zip(&zip).unwrap();
        let changes: [fn(&mut Profile); 7] = [
            |pack| pack.design = None,
            |pack| pack.design = Some(STARTING_POINTS[1].1),
            |pack| pack.category = None,
            |pack| pack.license = "MIT".into(),
            |pack| pack.credits = "Anna".into(),
            |pack| pack.notes.push("color".into()),
            |pack| pack.switch.unknown[0].volume = 0.5,
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut pack = pack();
            assert!(pack.is_only_its_design());
            change(&mut pack);
            assert!(!pack.is_only_its_design(), "change {index}");
        }
    }

    /// The website has the same test.
    #[test]
    fn the_color_is_that_of_the_closest_starting_point() {
        for (category, design) in STARTING_POINTS {
            assert_eq!(design.category(), category);
        }
        let category = |values| Design::new(DESIGN_VERSION, values).unwrap().category();
        // A deep sound with a strong click is clicky, not thocky.
        assert_eq!(category([80, 70, 62, 3, 58, 45]), Category::Clicky);
        assert_eq!(category([85, 10, 70, 0, 60, 50]), Category::Thocky);
    }

    #[test]
    fn more_depth_is_lower() {
        let bright = [0, 25, 50, 75, 100].map(|value| above(&moved(0, value), 2_000.0));
        assert!(bright.is_sorted_by(|high, low| high > low), "{bright:?}");
    }

    #[test]
    fn more_click_is_sharper() {
        let sharp = [0, 25, 50, 75, 100].map(|value| above(&moved(1, value), 5_000.0));
        assert!(sharp.is_sorted_by(|low, high| low < high), "{sharp:?}");
    }

    #[test]
    fn more_body_is_more_hollow() {
        let solid = [0, 25, 50, 75, 100].map(|value| above(&moved(2, value), 700.0));
        assert!(solid.is_sorted_by(|high, low| high > low), "{solid:?}");
    }

    #[test]
    fn more_spring_sings_longer() {
        let sings = [0, 25, 50, 75, 100].map(|value| left_after(&moved(3, value), 40));
        assert!(sings.is_sorted_by(|low, high| low < high), "{sings:?}");
    }

    #[test]
    fn more_length_is_longer() {
        let long = [0, 25, 50, 75, 100].map(|value| left_after(&moved(4, value), 8));
        assert!(long.is_sorted_by(|low, high| low < high), "{long:?}");
    }

    #[test]
    fn more_softness_is_duller_and_softer() {
        let steps = [0, 25, 50, 75, 100].map(|value| moved(5, value));
        let bright = steps.each_ref().map(|step| above(step, 3_000.0));
        let loud = steps
            .each_ref()
            .map(|step| energy(step) * above(step, 700.0));
        assert!(bright.is_sorted_by(|high, low| high > low), "{bright:?}");
        assert!(loud.is_sorted_by(|high, low| high > low), "{loud:?}");
    }

    #[test]
    fn wide_keys_are_lower_and_letting_go_is_softer() {
        for (category, design) in STARTING_POINTS {
            let [key, space, up] = ["key_down_1.wav", "space_down_1.wav", "key_up_1.wav"]
                .map(|file| one(design, file));
            assert!(
                above(&space, 2_000.0) < above(&key, 2_000.0),
                "{category:?}"
            );
            assert!(energy(&up) < energy(&key) * 0.6, "{category:?}");
        }
    }

    #[test]
    fn no_two_recordings_are_the_same() {
        for (category, design) in STARTING_POINTS {
            let mut sounds: Vec<_> = design.sounds().map(|(_, samples)| samples).collect();
            let count = sounds.len();
            sounds.sort();
            sounds.dedup();
            assert_eq!(sounds.len(), count, "{category:?}");
        }
    }

    #[test]
    fn wrong_values_and_unknown_versions_are_refused() {
        assert!(Design::new(DESIGN_VERSION, [100; 6]).is_some());
        assert!(Design::new(DESIGN_VERSION, [0; 6]).is_some());
        for slider in 0..6 {
            for wrong in [101, 256, 300, u32::MAX] {
                let mut values = [50; 6];
                values[slider] = wrong;
                assert_eq!(Design::new(DESIGN_VERSION, values), None, "{values:?}");
            }
        }
        assert_eq!(Design::new(0, [50; 6]), None);
        assert_eq!(Design::new(DESIGN_VERSION + 1, [50; 6]), None);
    }

    /// If this fails, designs that people already made would sound different. After the first
    /// release, add a new version instead of changing the file.
    #[test]
    fn designs_sound_the_same_as_in_the_shared_file() {
        let shared: Value =
            serde_json::from_str(include_str!("../../profile-spec/designs.json")).unwrap();
        let numbers = |value: &Value| -> Vec<u64> {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap())
                .collect()
        };
        assert_eq!(shared["version"], DESIGN_VERSION);
        let names = ["depth", "click", "body", "spring", "length", "softness"];
        for (point, (category, design)) in shared["starting_points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(STARTING_POINTS)
        {
            assert_eq!(point["category"], category.name());
            assert_eq!(
                names.map(|name| point[name].as_u64().unwrap()),
                design.values().map(u64::from)
            );
        }
        for (name, (low, high)) in names.into_iter().zip(SURPRISE) {
            assert_eq!(
                numbers(&shared["surprise"][name]),
                [low, high].map(u64::from)
            );
        }
        let checks = shared["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 14);
        for check in checks {
            let values: Vec<_> = numbers(&check["values"])
                .into_iter()
                .map(|n| n as u32)
                .collect();
            let design = Design::new(DESIGN_VERSION, values.try_into().unwrap()).unwrap();
            assert_eq!(check["sound"], design.checksum(), "{:?}", design.values());
        }
    }
}
