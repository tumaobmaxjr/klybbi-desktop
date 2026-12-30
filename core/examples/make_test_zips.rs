//! Makes the sound packs in `profile-spec/test-zips`. Run it again after changing them:
//! `cargo run -p klybbi-core --example make_test_zips`
//!
//! The sounds are short made-up clicks, so they have no license to follow.

use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const START: &str = "format_version = 1\nname = \"Test\"\nauthor = \"Klybbi\"\nlicense = \"CC0\"\n";
const DEFAULT: &str = "[default]\ndown = [\"click.wav\"]\n";
const EVERYTHING: &str = r#"format_version = 1
name = "Everything"
author = "Klybbi"
license = "CC0"
description = "Uses every part of the format."
credits = """
First line
Second line
"""
category = "thocky"

[default]
down = ["down_1.wav", "down_2.wav"]
up = ["up_1.wav"]

[groups.arrows]
down = ["arrow_1.wav"]
volume_percent = 80

[groups.modifiers]
down = []
up = []

[keys.ArrowUp]
pitch_percent = -10

[keys.ShiftLeft]
down = ["down_1.wav"]

[keys.Space]
down = ["space 1.wav"]
up = ["space-up.wav"]

[variation]
pitch_percent = 0
volume_percent = 20
"#;
const UNKNOWN_NAMES: &str = r#"
category = "crunchy"
color = "red"

[default]
down = ["click.wav"]
dwon = ["click.wav"]

[groups.gamepad]
down = ["click.wav"]

[keys.Spacebar]
down = ["click.wav"]
"#;

const DESIGN: &str = r#"
[design]
version = 1
depth = 45
click = 0
body = 25
spring = 4
length = 45
softness = 100
"#;

fn main() -> std::io::Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../profile-spec/test-zips");
    for (name, bytes) in packs() {
        let path = folder.join(format!("{name}.zip"));
        fs::create_dir_all(path.parent().unwrap_or(&folder))?;
        fs::write(path, bytes)?;
    }
    Ok(())
}

fn packs() -> Vec<(&'static str, Vec<u8>)> {
    let click = &wav(48_000, 1, 480);
    let smallest = format!("{START}{DEFAULT}");
    let normal = &pack(&smallest, click);
    let edited = |from: &str, to: &str| pack(&smallest.replace(from, to), click);
    let huge = wav(48_000, 1, 2_000_000);

    let mut damaged = normal.clone();
    let middle = position(&damaged, b"sounds/click.wav") + 60;
    damaged[middle] ^= 0xFF;

    // The zip says that this sound is small, but it is 4 MB.
    let mut wrong_size = pack(&smallest, &huge);
    let size = (huge.len() as u32).to_le_bytes();
    while let Some(at) = wrong_size.windows(4).position(|bytes| bytes == size) {
        wrong_size[at..at + 4].copy_from_slice(&1_000_u32.to_le_bytes());
    }

    let five_seconds = wav(48_000, 1, 5 * 48_000);
    let many_sounds: Vec<String> = (0..50).map(|i| format!("{i}.wav")).collect();
    let total = format!("{START}[default]\ndown = {many_sounds:?}\n");
    let mut total = vec![("profile.toml".to_owned(), total.into_bytes())];
    total.extend(
        many_sounds
            .iter()
            .map(|file| (format!("sounds/{file}"), five_seconds.clone())),
    );

    let mut many_files = vec![("profile.toml".to_owned(), smallest.clone().into_bytes())];
    many_files.extend((0..1_000).map(|i| (i.to_string(), Vec::new())));

    let everything = [
        "down_1.wav",
        "down_2.wav",
        "up_1.wav",
        "arrow_1.wav",
        "space 1.wav",
        "space-up.wav",
    ];
    let everything = everything.map(|file| (format!("sounds/{file}"), click.clone()));
    let mut everything = everything.to_vec();
    everything.push(("profile.toml".to_owned(), EVERYTHING.into()));

    vec![
        ("good/smallest", normal.clone()),
        ("good/everything", zip(&everything)),
        (
            "good/unknown-names",
            pack(&format!("{START}{UNKNOWN_NAMES}"), click),
        ),
        // The sound isn't what these sliders make, but it plays as it is.
        ("good/designed", pack(&format!("{smallest}{DESIGN}"), click)),
        // Older apps play these too, so newer ones must.
        (
            "good/newer-design",
            pack(
                &format!("{smallest}[design]\nversion = 2\nwarmth = 7\n"),
                click,
            ),
        ),
        (
            "good/odd-design",
            pack(&format!("{START}design = \"soft\"\n{DEFAULT}"), click),
        ),
        (
            "good/windows-text",
            pack(
                &format!("\u{feff}{}", smallest.replace('\n', "\r\n")),
                click,
            ),
        ),
        (
            "good/extra-files",
            zip(&[
                ("../outside.txt".to_owned(), b"never unpacked".to_vec()),
                ("__MACOSX/._profile.toml".to_owned(), vec![0; 10]),
                ("profile.toml".to_owned(), smallest.clone().into_bytes()),
                ("sounds/click.wav".to_owned(), click.clone()),
                ("sounds/unused.wav".to_owned(), b"not a sound".to_vec()),
            ]),
        ),
        ("broken/not-a-zip.text", b"This is only text.".to_vec()),
        (
            "broken/not-a-zip.cut-off",
            normal[..normal.len() / 2].to_vec(),
        ),
        ("broken/not-a-zip.damaged", damaged),
        ("broken/too-big.files", zip(&many_files)),
        ("broken/too-big.sounds", zip(&total)),
        (
            "broken/too-big.profile",
            pack(&format!("{smallest}#{}", " ".repeat(300_000)), click),
        ),
        (
            "broken/no-profile",
            zip(&[("sounds/click.wav".to_owned(), click.clone())]),
        ),
        (
            "broken/profile-in-folder",
            zip(&[
                (
                    "Test/profile.toml".to_owned(),
                    smallest.clone().into_bytes(),
                ),
                ("Test/sounds/click.wav".to_owned(), click.clone()),
            ]),
        ),
        (
            "broken/broken-profile.syntax",
            edited("[default]", "[default"),
        ),
        (
            "broken/broken-profile.no-name",
            edited("name = \"Test\"\n", ""),
        ),
        (
            "broken/broken-profile.no-version",
            edited("format_version = 1\n", ""),
        ),
        (
            "broken/broken-profile.not-utf8",
            zip(&[("profile.toml".to_owned(), b"name = \"\xFF\"".to_vec())]),
        ),
        // Everything else is different too, so the version must be checked first.
        (
            "broken/newer-version",
            pack("format_version = 2\nname = 5\n", click),
        ),
        (
            "broken/wrong-value.version",
            edited("format_version = 1", "format_version = 0"),
        ),
        ("broken/wrong-value.empty-name", edited("\"Test\"", "\" \"")),
        (
            "broken/wrong-value.long-name",
            edited(
                "Test",
                "Much too long. Much too long. Much too long. Much too long. Yes.",
            ),
        ),
        (
            "broken/wrong-value.volume",
            edited("[default]", "[default]\nvolume_percent = 201"),
        ),
        (
            "broken/wrong-value.not-a-number",
            edited("[default]", "[default]\npitch_percent = nan"),
        ),
        ("broken/no-default-sound", edited("\"click.wav\"", "")),
        (
            "broken/bad-file-name.outside",
            edited("click.wav", "../../click.wav"),
        ),
        (
            "broken/bad-file-name.drive",
            edited("click.wav", "C:/click.wav"),
        ),
        ("broken/bad-file-name.mp3", edited("click.wav", "click.mp3")),
        ("broken/missing-sound", edited("click.wav", "clack.wav")),
        (
            "broken/bad-sound.44100-hz",
            pack(&smallest, &wav(44_100, 1, 480)),
        ),
        (
            "broken/bad-sound.stereo",
            pack(&smallest, &wav(48_000, 2, 480)),
        ),
        (
            "broken/bad-sound.empty",
            pack(&smallest, &wav(48_000, 1, 0)),
        ),
        (
            "broken/bad-sound.not-a-wav",
            pack(&smallest, b"This is only text."),
        ),
        (
            "broken/sound-too-long.just",
            pack(&smallest, &wav(48_000, 1, 5 * 48_000 + 1)),
        ),
        ("broken/sound-too-long.huge", pack(&smallest, &huge)),
        ("broken/not-a-zip.wrong-size", wrong_size),
    ]
}

fn pack(profile: &str, click: &[u8]) -> Vec<u8> {
    zip(&[
        ("profile.toml".to_owned(), profile.into()),
        ("sounds/click.wav".to_owned(), click.to_vec()),
    ])
}

fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(name.as_str(), SimpleFileOptions::default())
            .expect("a new file fits in the zip");
        zip.write_all(bytes).expect("memory can be written");
    }
    zip.finish().expect("the zip can be finished").into_inner()
}

/// A click that fades out within 10 ms, then silence.
fn wav(sample_rate: u32, channels: u16, frames: u32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).expect("memory can be written");
    for frame in 0..frames {
        let level = 12_000.0 * (1.0 - frame as f32 / 480.0).max(0.0);
        let sample = (level * (frame as f32 * 0.4).cos()) as i16;
        for _ in 0..channels {
            writer.write_sample(sample).expect("memory can be written");
        }
    }
    writer.finalize().expect("memory can be written");
    bytes.into_inner()
}

fn position(bytes: &[u8], text: &[u8]) -> usize {
    bytes
        .windows(text.len())
        .position(|part| part == text)
        .expect("the text is in the zip")
}
