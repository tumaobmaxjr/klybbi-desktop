//! What the engine and the panel say to each other.
//!
//! The engine starts the panel and holds both ends of the line, so no other program can
//! join in. Each message is one line of JSON.
//!
//! Nothing here may ever say that a certain key was pressed.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};

/// Everything that the panel shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// A license key was entered. Without one, Klybbi makes no sound.
    pub licensed: bool,
    /// The key that was just entered is not real.
    pub wrong_key: bool,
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwitchInfo {
    pub id: String,
    pub name: String,
    pub group: Group,
}

/// Each group has its own color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToPanel {
    /// Always the first message. `icon` is where the tray icon is, to open beside it.
    Open { icon: Option<Place>, state: State },
    /// Something changed outside the panel, such as Mute in the icon's menu, or a license
    /// key was checked.
    Changed(State),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToEngine {
    /// Also ends "Mute for 1 hour".
    SetOn(bool),
    SetVolume(u8),
    /// Choose a switch by its `id`.
    Pick(String),
    /// The explanation for new users was read.
    Understood,
    /// A license key that the user entered. The engine answers with `ToPanel::Changed`.
    Unlock(String),
    /// Hear if Klybbi works on this PC, also without a license key.
    TestSound,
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
    fn nonsense_is_an_error() {
        assert!(receive::<ToEngine>(&mut "hello\n".as_bytes()).is_err());
    }
}
