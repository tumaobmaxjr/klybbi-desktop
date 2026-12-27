//! Finds a switch by its id: the name of a built-in one, or the path of a sound pack zip.

use crate::builtin;
use anyhow::{Context, Result, ensure};
use klybbi_core::{Category, LARGEST_ZIP, Profile};
use klybbi_link::{Group, SwitchInfo};
use std::path::Path;

pub fn load(id: &str) -> Result<Profile> {
    match builtin::load(id) {
        Some(profile) => profile,
        None => read_pack(Path::new(id)),
    }
}

/// What the panel shows about a switch.
pub fn info(id: &str, profile: &Profile) -> SwitchInfo {
    SwitchInfo {
        id: id.into(),
        name: profile.name.clone(),
        group: match profile.category {
            Some(Category::Creamy) => Group::Creamy,
            Some(Category::Thocky) => Group::Thocky,
            Some(Category::Clacky) => Group::Clacky,
            Some(Category::Clicky) => Group::Clicky,
            Some(Category::Quiet) | None => Group::Quiet,
        },
    }
}

pub fn built_in() -> Result<Vec<SwitchInfo>> {
    let switches = builtin::SWITCHES.iter();
    switches.map(|(id, _)| Ok(info(id, &load(id)?))).collect()
}

fn read_pack(path: &Path) -> Result<Profile> {
    let size = std::fs::metadata(path)
        .with_context(|| {
            let names: Vec<_> = builtin::SWITCHES.iter().map(|(name, _)| *name).collect();
            let names = names.join(", ");
            format!("no sound pack here, and no built-in switch has this name. Built in: {names}")
        })?
        .len();
    ensure!(size <= LARGEST_ZIP, "this sound pack is too big");
    let bytes = std::fs::read(path).context("can't open this sound pack")?;
    Ok(Profile::from_zip(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_switch_can_be_shown() {
        let switches = built_in().unwrap();
        assert_eq!(switches.len(), builtin::SWITCHES.len());
        let bamboo = switches
            .iter()
            .find(|switch| switch.id == "bamboo")
            .unwrap();
        assert_eq!(
            (bamboo.name.as_str(), bamboo.group),
            ("Bamboo", Group::Thocky)
        );
    }

    #[test]
    fn a_wrong_name_says_which_ones_exist() {
        let error = load("tunder").err().unwrap().to_string();
        assert!(error.contains("thunder"), "{error}");
    }
}
