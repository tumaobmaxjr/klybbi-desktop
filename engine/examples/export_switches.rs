//! Writes every built-in switch as a zip, and `switches.json` with their names, groups and
//! credits. The website copies that folder:
//! `cargo run --release -p klybbi-engine --example export_switches -- <folder>`

use anyhow::{Context, Result};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

#[allow(dead_code)]
#[path = "../src/builtin.rs"]
mod builtin;

fn main() -> Result<()> {
    let folder = std::env::args_os().nth(1).map(PathBuf::from);
    let folder = folder.context("give a folder to write to")?;
    fs::create_dir_all(&folder)?;

    let mut list = Vec::new();
    for (name, zip) in builtin::SWITCHES {
        let profile = builtin::load(name).context("not found")??;
        let file = format!("{name}.zip");
        fs::write(folder.join(&file), zip)?;
        list.push(json!({
            "file": file,
            "name": profile.name,
            "category": profile.category.context("has no category")?,
            "description": profile.description,
            "author": profile.author,
            "license": profile.license,
            "credits": profile.credits.trim(),
            "license_text": license_text(name)?,
            "first": *name == builtin::FIRST,
        }));
    }
    let list = serde_json::to_string_pretty(&json!({ "switches": list }))?;
    fs::write(folder.join("switches.json"), list + "\n")?;
    println!("Wrote {} switches", builtin::SWITCHES.len());
    Ok(())
}

fn license_text(switch: &str) -> Result<String> {
    let profile = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../profiles")
        .join(switch);
    for file in fs::read_dir(profile)? {
        let path = file?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with("LICENSE") {
            return Ok(fs::read_to_string(&path)?.replace("\r\n", "\n"));
        }
    }
    anyhow::bail!("{switch} has no license file")
}
