//! Reads sound packs. The format is described in `profile-spec/FORMAT.md`.
//!
//! A sound pack can come from anyone, so nothing in it is trusted: sizes are limited
//! while reading, and nothing is ever written to disk.

use crate::key::is_group;
use crate::{
    Category, Choice, Design, FORMAT_VERSION, Key, SAMPLE_RATE, Sound, SoundError, Switch,
    Variation,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::io::{Cursor, Read};
use zip::ZipArchive;
use zip::result::ZipError;

/// The largest zip file that is accepted.
pub const LARGEST_ZIP: u64 = 25 * 1024 * 1024;

const LARGEST_PROFILE: u64 = 256 * 1024;
const LONGEST_SOUND_SECONDS: u64 = 5;
/// 16-bit samples, plus some space for the WAV header.
const LARGEST_SOUND: u64 = LONGEST_SOUND_SECONDS * SAMPLE_RATE as u64 * 2 + 64 * 1024;
const LARGEST_TOTAL: u64 = 20 * 1024 * 1024;
const MOST_FILES: usize = 1_000;
const MOST_NOTES: usize = 20;

/// A sound pack, checked and ready to play.
#[derive(Debug)]
pub struct Profile {
    pub name: String,
    pub author: String,
    pub license: String,
    pub description: String,
    pub credits: String,
    pub category: Option<Category>,
    /// The sliders that made it, if it was designed in Klybbi.
    pub design: Option<Design>,
    pub switch: Switch,
    /// The file name of each sound in `switch`, in the same order.
    pub files: Vec<String>,
    /// Things that were skipped, to show to the person who made the pack.
    pub notes: Vec<String>,
}

#[derive(Debug)]
pub enum ProfileError {
    NotAZip,
    TooBig,
    NoProfile,
    ProfileInFolder,
    BrokenProfile(String),
    NewerVersion(i64),
    WrongValue(String),
    NoDefaultSound,
    BadFileName(String),
    MissingSound(String),
    BadSound(String, SoundError),
    SoundTooLong(String),
}

#[derive(Deserialize)]
struct Version {
    format_version: i64,
}

#[derive(Deserialize)]
struct File {
    name: String,
    author: String,
    license: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    credits: String,
    category: Option<String>,
    /// Any value, because older apps also play a pack in which this is wrong.
    design: Option<toml::Value>,
    #[serde(default)]
    default: Section,
    #[serde(default)]
    groups: BTreeMap<String, Section>,
    #[serde(default)]
    keys: BTreeMap<String, Section>,
    #[serde(default)]
    variation: VariationSection,
}

/// Anything left out comes from the next section: key, then group, then default.
#[derive(Deserialize, Default)]
struct Section {
    down: Option<Vec<String>>,
    up: Option<Vec<String>>,
    volume_percent: Option<f32>,
    pitch_percent: Option<f32>,
}

#[derive(Deserialize)]
#[serde(default)]
struct VariationSection {
    pitch_percent: f32,
    volume_percent: f32,
}

impl Default for VariationSection {
    fn default() -> Self {
        Self {
            pitch_percent: 3.0,
            volume_percent: 10.0,
        }
    }
}

impl Profile {
    /// Reads a sound pack from the bytes of a zip file.
    pub fn from_zip(bytes: &[u8]) -> Result<Self, ProfileError> {
        if bytes.len() as u64 > LARGEST_ZIP {
            return Err(ProfileError::TooBig);
        }
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ProfileError::NotAZip)?;
        if zip.len() > MOST_FILES {
            return Err(ProfileError::TooBig);
        }
        let text = read_profile(&mut zip)?;
        let file: File = toml::from_str(&text).map_err(broken)?;
        file.check()?;
        let design = file.design.clone().and_then(Design::from_toml);
        let notes = file.skipped(&text, design);

        let mut sounds = Sounds {
            zip,
            files: Vec::new(),
            sounds: Vec::new(),
            size: 0,
        };
        let unknown = sounds.choices(&[&file.default])?;
        let mut keys = Vec::new();
        for key in Key::all() {
            let (name, group) = key.name_and_group();
            let sections = [
                file.keys.get(name),
                file.groups.get(group),
                Some(&file.default),
            ];
            let sections: Vec<&Section> = sections.into_iter().flatten().collect();
            keys.push(sounds.choices(&sections)?);
        }

        Ok(Self {
            name: file.name,
            author: file.author,
            license: file.license,
            description: file.description,
            credits: file.credits,
            category: file.category.as_deref().and_then(Category::from_name),
            design,
            switch: Switch {
                sounds: sounds.sounds,
                keys,
                unknown,
                variation: Variation {
                    speed: file.variation.pitch_percent / 100.0,
                    volume: file.variation.volume_percent / 100.0,
                },
            },
            files: sounds.files,
            notes,
        })
    }

    /// `false` if there is anything else in it than what its sliders make, such as a recording,
    /// or something from a newer Klybbi that this one doesn't know.
    pub fn is_only_its_design(&self) -> bool {
        let made = self.design.map(|design| {
            let zip = design.to_zip(&self.name, &self.author);
            Self::from_zip(&zip)
        });
        made.is_some_and(|made| {
            made.is_ok_and(|made| {
                let texts = |pack: &Self| {
                    let texts = [&pack.license, &pack.description, &pack.credits];
                    texts.map(String::clone)
                };
                texts(&made) == texts(self)
                    && self.notes.is_empty()
                    && made.category == self.category
                    && made.switch == self.switch
            })
        })
    }
}

type Zip<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// The text of `profile.toml`, if this version of Klybbi can read it.
fn read_profile(zip: &mut Zip) -> Result<String, ProfileError> {
    let bytes = match read_file(zip, "profile.toml", LARGEST_PROFILE)? {
        ReadFile::Found(bytes) => bytes,
        ReadFile::TooBig => return Err(ProfileError::TooBig),
        ReadFile::Missing => {
            let in_folder = zip
                .file_names()
                .flatten()
                .any(|name| name.ends_with("/profile.toml"));
            return Err(if in_folder {
                ProfileError::ProfileInFolder
            } else {
                ProfileError::NoProfile
            });
        }
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| ProfileError::BrokenProfile("it isn't saved as UTF-8 text".into()))?;
    // The version comes first, because the rest may be different in a newer one.
    let version = toml::from_str::<Version>(&text)
        .map_err(broken)?
        .format_version;
    if version > FORMAT_VERSION {
        return Err(ProfileError::NewerVersion(version));
    }
    if version < 1 {
        return Err(ProfileError::WrongValue("format_version must be 1".into()));
    }
    Ok(text)
}

/// The message shows a piece of the file, so hidden characters are taken out.
fn broken(error: toml::de::Error) -> ProfileError {
    let hidden = |c: char| c.is_control() && c != '\n';
    ProfileError::BrokenProfile(error.to_string().replace(hidden, "?"))
}

enum ReadFile {
    Found(Vec<u8>),
    Missing,
    TooBig,
}

/// Counts the bytes while unpacking, because the size written in a zip can be a lie.
fn read_file(zip: &mut Zip, name: &str, largest: u64) -> Result<ReadFile, ProfileError> {
    let file = match zip.by_name(name) {
        Ok(file) => file,
        Err(ZipError::FileNotFound) => return Ok(ReadFile::Missing),
        Err(_) => return Err(ProfileError::NotAZip),
    };
    let mut bytes = Vec::new();
    file.take(largest + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ProfileError::NotAZip)?;
    Ok(if bytes.len() as u64 > largest {
        ReadFile::TooBig
    } else {
        ReadFile::Found(bytes)
    })
}

impl File {
    fn check(&self) -> Result<(), ProfileError> {
        let texts = [
            ("name", &self.name, 1, 60),
            ("author", &self.author, 1, 100),
            ("license", &self.license, 1, 100),
            ("description", &self.description, 0, 300),
            ("credits", &self.credits, 0, 1_000),
        ];
        for (field, text, shortest, longest) in texts {
            let length = text.trim().chars().count();
            if length < shortest {
                return Err(ProfileError::WrongValue(format!("{field} is empty")));
            }
            if text.chars().count() > longest {
                return Err(ProfileError::WrongValue(format!(
                    "{field} is longer than {longest} characters"
                )));
            }
            let hidden = |c: char| c.is_control() && !(field == "credits" && "\r\n\t".contains(c));
            if text.chars().any(hidden) {
                return Err(ProfileError::WrongValue(format!(
                    "{field} contains characters that can't be shown"
                )));
            }
        }

        let sections = self.groups.values().chain(self.keys.values());
        for section in sections.chain([&self.default]) {
            check_range("volume_percent", section.volume_percent, 0.0, 200.0)?;
            check_range("pitch_percent", section.pitch_percent, -50.0, 100.0)?;
        }
        let variation = &self.variation;
        check_range(
            "variation pitch_percent",
            Some(variation.pitch_percent),
            0.0,
            20.0,
        )?;
        check_range(
            "variation volume_percent",
            Some(variation.volume_percent),
            0.0,
            50.0,
        )?;

        if self.default.down.as_ref().is_none_or(Vec::is_empty) {
            return Err(ProfileError::NoDefaultSound);
        }
        Ok(())
    }
}

impl File {
    /// Names we don't know are skipped, so that a later version can add new ones.
    /// Often they are typing mistakes, so say which ones.
    fn skipped(&self, text: &str, design: Option<Design>) -> Vec<String> {
        const FIELDS: [&str; 12] = [
            "format_version",
            "name",
            "author",
            "license",
            "description",
            "credits",
            "category",
            "design",
            "default",
            "groups",
            "keys",
            "variation",
        ];
        const SECTION: [&str; 4] = ["down", "up", "volume_percent", "pitch_percent"];
        const VARIATION: [&str; 2] = ["pitch_percent", "volume_percent"];

        let mut skipped = Vec::new();
        if let Some(category) = &self.category
            && Category::from_name(category).is_none()
        {
            skipped.push(format!("category {category:?}"));
        }
        if self.design.is_some() && design.is_none() {
            skipped.push("design".into());
        }
        let keys = self.keys.keys().filter(|key| Key::from_name(key).is_none());
        skipped.extend(keys.map(|key| format!("key {key:?}")));
        let groups = self.groups.keys().filter(|group| !is_group(group));
        skipped.extend(groups.map(|group| format!("group {group:?}")));

        let all = toml::from_str::<toml::Table>(text).unwrap_or_default();
        let mut fields = |place: &str, table: &toml::Table, known: &[&str]| {
            let unknown = table
                .keys()
                .filter(|field| !known.contains(&field.as_str()));
            skipped.extend(unknown.map(|field| format!("field {field:?} in {place}")));
        };
        fields("profile.toml", &all, &FIELDS);
        for (name, value) in &all {
            let Some(table) = value.as_table() else {
                continue;
            };
            match name.as_str() {
                "default" => fields("[default]", table, &SECTION),
                "variation" => fields("[variation]", table, &VARIATION),
                "groups" | "keys" => {
                    for (key, section) in table {
                        if let Some(section) = section.as_table() {
                            fields(
                                &format!("[{name}.{}]", key.escape_debug()),
                                section,
                                &SECTION,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        skipped.truncate(MOST_NOTES);
        let note = |what| format!("Klybbi doesn't know the {what}, so it was skipped.");
        skipped.into_iter().map(note).collect()
    }
}

fn check_range(field: &str, value: Option<f32>, low: f32, high: f32) -> Result<(), ProfileError> {
    // Written this way so that "not a number" is refused too.
    if value.is_none_or(|value| (low..=high).contains(&value)) {
        Ok(())
    } else {
        Err(ProfileError::WrongValue(format!(
            "{field} must be from {low} to {high}"
        )))
    }
}

/// Loads each sound file once, also when many keys use it.
struct Sounds<'a> {
    zip: Zip<'a>,
    files: Vec<String>,
    sounds: Vec<Sound>,
    size: u64,
}

impl Sounds<'_> {
    /// Down and up for one key. The first section that has a value wins.
    fn choices(&mut self, sections: &[&Section]) -> Result<[Choice; 2], ProfileError> {
        let first = |value: fn(&Section) -> Option<f32>| sections.iter().find_map(|s| value(s));
        let volume = first(|section| section.volume_percent).unwrap_or(100.0) / 100.0;
        let speed = 1.0 + first(|section| section.pitch_percent).unwrap_or(0.0) / 100.0;
        let mut choice = |files: fn(&Section) -> Option<&Vec<String>>| {
            let files = sections.iter().find_map(|section| files(section));
            let sounds = files.into_iter().flatten().map(|file| self.load(file));
            Ok(Choice {
                sounds: sounds.collect::<Result<_, ProfileError>>()?,
                volume,
                speed,
            })
        };
        Ok([choice(|s| s.down.as_ref())?, choice(|s| s.up.as_ref())?])
    }

    fn load(&mut self, file: &str) -> Result<usize, ProfileError> {
        if let Some(index) = self.files.iter().position(|known| known == file) {
            return Ok(index);
        }
        if !is_plain_file_name(file) {
            return Err(ProfileError::BadFileName(file.chars().take(80).collect()));
        }
        let path = format!("sounds/{file}");
        let bytes = match read_file(&mut self.zip, &path, LARGEST_SOUND)? {
            ReadFile::Found(bytes) => bytes,
            ReadFile::Missing => return Err(ProfileError::MissingSound(file.into())),
            ReadFile::TooBig => return Err(ProfileError::SoundTooLong(file.into())),
        };
        self.size += bytes.len() as u64;
        if self.size > LARGEST_TOTAL {
            return Err(ProfileError::TooBig);
        }
        let sound =
            Sound::from_wav(&bytes).map_err(|error| ProfileError::BadSound(file.into(), error))?;
        if sound.samples().len() as u64 > LONGEST_SOUND_SECONDS * u64::from(SAMPLE_RATE) {
            return Err(ProfileError::SoundTooLong(file.into()));
        }
        self.files.push(file.into());
        self.sounds.push(sound);
        Ok(self.sounds.len() - 1)
    }
}

/// Only simple names, so a pack can never point outside its own `sounds` folder.
fn is_plain_file_name(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || " _-.".contains(c);
    name.len() <= 64
        && name.ends_with(".wav")
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(allowed)
}

impl ProfileError {
    /// A fixed name for each problem. The website uses the same ones.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotAZip => "not-a-zip",
            Self::TooBig => "too-big",
            Self::NoProfile => "no-profile",
            Self::ProfileInFolder => "profile-in-folder",
            Self::BrokenProfile(_) => "broken-profile",
            Self::NewerVersion(_) => "newer-version",
            Self::WrongValue(_) => "wrong-value",
            Self::NoDefaultSound => "no-default-sound",
            Self::BadFileName(_) => "bad-file-name",
            Self::MissingSound(_) => "missing-sound",
            Self::BadSound(..) => "bad-sound",
            Self::SoundTooLong(_) => "sound-too-long",
        }
    }
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAZip => write!(f, "This file is broken or isn't a zip file."),
            Self::TooBig => write!(f, "This sound pack is too big."),
            Self::NoProfile => write!(f, "This zip has no profile.toml, so it isn't a sound pack."),
            Self::ProfileInFolder => write!(
                f,
                "profile.toml is inside a folder. Zip the files themselves, not the folder around them."
            ),
            Self::BrokenProfile(problem) => write!(f, "profile.toml can't be read: {problem}"),
            Self::NewerVersion(_) => write!(
                f,
                "This sound pack was made for a newer version of Klybbi. Update Klybbi to use it."
            ),
            Self::WrongValue(problem) => write!(f, "profile.toml has a wrong value: {problem}."),
            Self::NoDefaultSound => write!(
                f,
                "profile.toml needs at least one \"down\" sound under [default]."
            ),
            Self::BadFileName(file) => write!(
                f,
                "{file:?} isn't an allowed file name. Use letters, numbers, spaces, - and _, ending in .wav."
            ),
            Self::MissingSound(file) => write!(f, "The sound \"{file}\" isn't in the zip."),
            Self::BadSound(file, error) => {
                write!(f, "The sound \"{file}\" can't be used: {error}.")
            }
            Self::SoundTooLong(file) => write!(
                f,
                "The sound \"{file}\" is longer than {LONGEST_SOUND_SECONDS} seconds."
            ),
        }
    }
}

impl std::error::Error for ProfileError {}
