//! The user's settings, in `%APPDATA%\Klybbi\settings.toml`.
//!
//! Saving happens on its own thread, so a slow disk never delays a sound. A crash or a
//! power cut while saving leaves the old settings or the backup.

use crate::builtin;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

const LOUDEST: u8 = 100;

/// The volume at which a switch sounds exactly as it was made.
const NORMAL_VOLUME: u8 = 80;

/// Moving a slider changes the volume many times, so wait until it stands still.
const SETTLE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub on: bool,
    pub volume: u8,
    pub release_sounds: bool,
    pub switch: String,
    /// The panel has opened by itself, which it does only the first time.
    pub welcomed: bool,
    /// The explanation for new users was read.
    pub understood: bool,
    /// The license key, or empty.
    pub license: String,
    pub look_for_updates: bool,
    /// The last day that it looked for a new version, counted from 1970.
    pub looked_on: u64,
    /// The newest version it found, or empty.
    pub newest: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            on: true,
            volume: NORMAL_VOLUME,
            release_sounds: true,
            switch: builtin::FIRST.into(),
            welcomed: false,
            understood: false,
            license: String::new(),
            look_for_updates: true,
            looked_on: 0,
            newest: String::new(),
        }
    }
}

impl Settings {
    /// The backup is used if the file is damaged, and the normal settings if both are.
    pub fn load(folder: &Path) -> Self {
        let settings = read(&file(folder)).or_else(|| read(&backup(folder)));
        let mut settings = settings.unwrap_or_default();
        settings.volume = settings.volume.min(LOUDEST);
        settings
    }

    /// What each sound is multiplied with. Ears hear small steps better when it is quiet,
    /// so the steps are smaller there.
    pub fn gain(&self) -> f32 {
        let volume = f32::from(self.volume.min(LOUDEST)) / f32::from(NORMAL_VOLUME);
        volume * volume
    }

    fn save(&self, folder: &Path) -> Result<()> {
        fs::create_dir_all(folder)?;
        let new = unfinished(folder);
        let mut out = File::create(&new)?;
        out.write_all(toml::to_string(self)?.as_bytes())?;
        out.sync_all()?;
        drop(out);
        // Never replace a good backup with a damaged file.
        if read(&file(folder)).is_some() {
            fs::rename(file(folder), backup(folder))?;
        }
        fs::rename(new, file(folder))?;
        Ok(())
    }
}

fn file(folder: &Path) -> PathBuf {
    folder.join("settings.toml")
}

fn backup(folder: &Path) -> PathBuf {
    folder.join("settings.backup.toml")
}

fn unfinished(folder: &Path) -> PathBuf {
    folder.join("settings.new.toml")
}

/// Deletes the settings when Klybbi is uninstalled. The folder stays if someone put other
/// files in it.
pub fn delete(folder: &Path) {
    for path in [file(folder), backup(folder), unfinished(folder)] {
        let _ = fs::remove_file(path);
    }
    let _ = fs::remove_dir(folder);
}

fn read(path: &Path) -> Option<Settings> {
    toml::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// Where the settings are kept.
pub fn folder() -> Result<PathBuf> {
    let roaming = std::env::var_os("APPDATA").context("Windows has no folder for settings")?;
    Ok(PathBuf::from(roaming).join("Klybbi"))
}

/// Saves settings in the background. Dropping it waits until the last ones are saved.
pub struct Saver {
    settings: Option<Sender<Settings>>,
    thread: Option<JoinHandle<()>>,
}

impl Saver {
    pub fn start(folder: PathBuf) -> Result<Self> {
        let (settings, changes) = channel();
        let thread = std::thread::Builder::new()
            .name("klybbi-settings".into())
            .spawn(move || save_changes(&changes, &folder))
            .context("couldn't start the settings thread")?;
        Ok(Self {
            settings: Some(settings),
            thread: Some(thread),
        })
    }

    pub fn save(&self, settings: &Settings) {
        if let Some(sender) = &self.settings {
            let _ = sender.send(settings.clone());
        }
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.settings = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn save_changes(changes: &Receiver<Settings>, folder: &Path) {
    while let Ok(mut settings) = changes.recv() {
        let closing = loop {
            match changes.recv_timeout(SETTLE) {
                Ok(newer) => settings = newer,
                Err(error) => break error == RecvTimeoutError::Disconnected,
            }
        };
        if let Err(error) = settings.save(folder) {
            eprintln!("Couldn't save the settings: {error:#}");
        }
        if closing {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty folder that is removed at the end of the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("klybbi-test-{}-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn changed() -> Settings {
        Settings {
            volume: 35,
            switch: "thunder".into(),
            release_sounds: false,
            ..Settings::default()
        }
    }

    #[test]
    fn settings_come_back_after_a_restart() {
        let folder = Folder::new("restart");
        assert_eq!(Settings::load(&folder.0), Settings::default());
        let saver = Saver::start(folder.0.clone()).unwrap();
        saver.save(&Settings::default());
        saver.save(&changed());
        drop(saver);
        assert_eq!(Settings::load(&folder.0), changed());
    }

    #[test]
    fn uninstalling_deletes_the_settings_but_no_other_files() {
        let folder = Folder::new("uninstall");
        for _ in 0..2 {
            changed().save(&folder.0).unwrap();
        }
        let other = folder.0.join("my notes.txt");
        fs::write(&other, "keep").unwrap();
        delete(&folder.0);
        let left: Vec<_> = fs::read_dir(&folder.0).unwrap().collect();
        assert_eq!(left.len(), 1);
        assert!(other.exists());

        fs::remove_file(other).unwrap();
        delete(&folder.0);
        assert!(!folder.0.exists());
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_backup() {
        let folder = Folder::new("damaged");
        changed().save(&folder.0).unwrap();
        Settings::default().save(&folder.0).unwrap();
        fs::write(file(&folder.0), "volume = 3").unwrap();
        fs::write(file(&folder.0), [0; 100]).unwrap();
        assert_eq!(Settings::load(&folder.0), changed());

        // Saving now must not put the damaged file in the backup's place.
        let loud = Settings {
            volume: 100,
            ..changed()
        };
        loud.save(&folder.0).unwrap();
        assert_eq!(read(&backup(&folder.0)), Some(changed()));
        assert_eq!(Settings::load(&folder.0), loud);
    }

    #[test]
    fn a_power_cut_between_the_two_renames_loses_nothing() {
        let folder = Folder::new("power");
        changed().save(&folder.0).unwrap();
        fs::rename(file(&folder.0), backup(&folder.0)).unwrap();
        assert_eq!(Settings::load(&folder.0), changed());
    }

    #[test]
    fn odd_values_are_corrected() {
        let folder = Folder::new("odd");
        fs::create_dir_all(&folder.0).unwrap();
        let text = "volume = 250\nfrom_the_future = 1";
        fs::write(file(&folder.0), text).unwrap();
        let settings = Settings::load(&folder.0);
        assert_eq!(settings.volume, 100);
        assert!(settings.on);
    }

    #[test]
    fn the_normal_volume_changes_nothing() {
        let gain = |volume| {
            Settings {
                volume,
                ..Settings::default()
            }
            .gain()
        };
        assert_eq!(gain(NORMAL_VOLUME), 1.0);
        assert_eq!(gain(0), 0.0);
        assert!(gain(100) > 1.5 && gain(100) < 1.6);
    }
}
