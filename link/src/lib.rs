//! What the engine and the panel say to each other.
//!
//! The engine starts the panel and holds both ends of the line, so no other program can
//! join in. Each message is one line of JSON.
//!
//! Nothing here may ever say that a certain key was pressed.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::{self, BufRead, Write};
use std::str::FromStr;

/// Everything that the panel shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub on: bool,
    /// Muted for an hour from the icon's menu.
    pub muted_for_now: bool,
    /// From 0 to 100.
    pub volume: u8,
    /// The `id` of the chosen switch.
    pub switch: String,
    pub switches: Vec<SwitchInfo>,
    /// Klybbi was never opened before, so explain where its icon is.
    pub first_time: bool,
    /// There is a newer version.
    pub newer: Option<Version>,
    pub release_sounds: bool,
    pub start_with_windows: bool,
    pub look_for_updates: bool,
    /// The chosen sound has changes that couldn't be saved.
    pub unsaved: bool,
    /// How many messages from this panel the engine had heard. If the user did something after
    /// that, this state must not undo it.
    pub heard: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwitchInfo {
    pub id: String,
    pub name: String,
    /// The real switch that was recorded, or empty.
    pub real: String,
    pub group: Group,
    /// Not built in, but made or added by the user.
    pub yours: bool,
    /// The sliders that made it, in the order of `Design::values`.
    pub design: Option<[u8; 6]>,
}

pub const LONGEST_NAME: usize = 60;

/// The name of a sound as both sides show it, or `None` if nothing is left of what was typed.
pub fn tidy(typed: &str) -> Option<String> {
    let name: String = typed.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(LONGEST_NAME).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.into())
}

/// Each group has its own color. The list of switches is in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Group {
    Creamy,
    Thocky,
    Clacky,
    Clicky,
    Quiet,
}

/// A place on the screen in real pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// A version, such as 1.2.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Version([u32; 3]);

impl Version {
    /// The version of this program. The engine and the panel always have the same one.
    pub fn this() -> Self {
        let version = env!("CARGO_PKG_VERSION");
        version.parse().expect("Cargo.toml has a normal version")
    }
}

impl FromStr for Version {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let numbers: Result<Vec<_>, _> = text.split('.').map(str::parse).collect();
        let numbers = numbers.map_err(|_| ())?;
        Ok(Self(numbers.try_into().map_err(|_| ())?))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToPanel {
    /// Always the first message. `icon` is where the tray icon is, to open beside it.
    Open { icon: Option<Place>, state: State },
    /// Something changed outside the panel, such as Mute in the icon's menu.
    Changed(State),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToEngine {
    /// The last state came too late, so the panel needs a newer one. This is no message from
    /// the user, and isn't counted in `heard`.
    Again,
    /// Also ends "Mute for 1 hour".
    SetOn(bool),
    SetVolume(u8),
    /// Choose a switch by its `id`.
    Pick(String),
    /// Makes a new sound that starts like the chosen switch, and chooses it.
    NewSound,
    /// The sliders of the sound with this id moved. It must be the chosen one.
    ChangeSound(String, [u8; 6]),
    /// The sound with this id has a new name.
    RenameSound(String, String),
    /// Puts the sound with this id in the Recycle Bin.
    DeleteSound(String),
    /// The explanation for new users was read.
    Understood,
    MuteForAnHour,
    SetReleaseSounds(bool),
    SetStartWithWindows(bool),
    SetLookForUpdates(bool),
    /// Ends Klybbi, and the panel with it.
    Exit,
}

/// Writes one message.
pub fn send(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

/// Waits for the next message. `None` means that the other side has closed.
pub fn receive<T: DeserializeOwned>(from: &mut impl BufRead) -> io::Result<Option<T>> {
    let mut line = String::new();
    if from.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    Ok(Some(serde_json::from_str(&line)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_arrive_as_they_were_sent() {
        let sent = [
            ToEngine::SetOn(false),
            ToEngine::Pick("a \"name\"\nwith two lines".into()),
            ToEngine::Pick("é".into()),
        ];
        let mut line = Vec::new();
        for message in &sent {
            send(&mut line, message).unwrap();
        }
        let mut line = line.as_slice();
        for message in sent {
            assert_eq!(receive(&mut line).unwrap(), Some(message));
        }
        assert_eq!(receive::<ToEngine>(&mut line).unwrap(), None);
    }

    #[test]
    fn a_name_is_the_same_for_both_sides() {
        assert_eq!(tidy(" Soft\n rain ").unwrap(), "Soft rain");
        assert_eq!(tidy(" \n"), None);
        assert_eq!(tidy(&"é".repeat(80)).unwrap().chars().count(), LONGEST_NAME);
        let long = format!("{} rain", "é".repeat(LONGEST_NAME - 1));
        let tidied = tidy(&long).unwrap();
        assert_eq!(tidy(&tidied).unwrap(), tidied, "it stays the same");
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let version = |text: &str| text.parse::<Version>();
        assert!(version("1.10.0") > version("1.9.9"));
        assert!(version("2.0.0") > version("1.99.99"));
        assert_eq!(version("0.1.0").unwrap().to_string(), "0.1.0");
        assert_eq!(Version::this().to_string(), env!("CARGO_PKG_VERSION"));
        for wrong in ["", "1", "1.2", "1.2.3.4", "1.2.3-beta", "a.b.c", "1.-2.3"] {
            assert!(version(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn nonsense_is_an_error() {
        assert!(receive::<ToEngine>(&mut "hello\n".as_bytes()).is_err());
    }
}
