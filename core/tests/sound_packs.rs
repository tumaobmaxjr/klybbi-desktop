//! Loads every zip in `profile-spec/test-zips`. The website runs the same ones.

use klybbi_core::{Category, Key, Motion, Profile, Sound};
use std::fs;
use std::path::{Path, PathBuf};

fn zips(folder: &str) -> Vec<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../profile-spec/test-zips")
        .join(folder);
    let files = fs::read_dir(path).unwrap();
    files.map(|file| file.unwrap().path()).collect()
}

fn good(name: &str) -> Profile {
    let zips = zips("good");
    let path = zips.iter().find(|path| path.file_stem().unwrap() == name);
    Profile::from_zip(&fs::read(path.unwrap()).unwrap()).unwrap()
}

/// The files, volume and speed that a key uses.
fn plays(profile: &Profile, key: &str, motion: Motion) -> (Vec<String>, f32, f32) {
    let choice = profile.switch.choice(Key::from_name(key), motion);
    let files = choice
        .sounds
        .iter()
        .map(|sound| profile.files[*sound].clone());
    (files.collect(), choice.volume, choice.speed)
}

#[test]
fn every_good_pack_loads() {
    let zips = zips("good");
    assert_eq!(zips.len(), 8);
    for path in zips {
        let pack = Profile::from_zip(&fs::read(&path).unwrap());
        assert!(pack.is_ok(), "{}: {:?}", path.display(), pack.err());
    }
}

/// The file name starts with the code of the problem.
#[test]
fn every_broken_pack_is_refused_for_the_right_reason() {
    let zips = zips("broken");
    assert_eq!(zips.len(), 30);
    for path in zips {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let expected = name.split('.').next().unwrap();
        match Profile::from_zip(&fs::read(&path).unwrap()) {
            Ok(_) => panic!("{name} was accepted"),
            Err(error) => assert_eq!(error.code(), expected, "{name}: {error}"),
        }
    }
}

#[test]
fn a_key_wins_over_its_group_and_the_group_over_the_default() {
    let pack = good("everything");
    let files = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
    let (down, up) = (Motion::Down, Motion::Up);
    let normal = (files(&["down_1.wav", "down_2.wav"]), 1.0, 1.0);

    assert_eq!(plays(&pack, "KeyA", down), normal);
    assert_eq!(plays(&pack, "a key we don't know", down), normal);
    assert_eq!(plays(&pack, "KeyA", up), (files(&["up_1.wav"]), 1.0, 1.0));
    assert_eq!(plays(&pack, "Space", down).0, files(&["space 1.wav"]));
    assert_eq!(plays(&pack, "Space", up).0, files(&["space-up.wav"]));
    // Sound and volume from the group, pitch from the key, release from the default.
    assert_eq!(
        plays(&pack, "ArrowUp", down),
        (files(&["arrow_1.wav"]), 0.8, 0.9)
    );
    assert_eq!(
        plays(&pack, "ArrowUp", up),
        (files(&["up_1.wav"]), 0.8, 0.9)
    );
    // An empty list is silent, but a single key can still have a sound.
    assert_eq!(plays(&pack, "ControlLeft", down).0, files(&[]));
    assert_eq!(plays(&pack, "ShiftLeft", down).0, files(&["down_1.wav"]));
    assert_eq!(plays(&pack, "ShiftLeft", up).0, files(&[]));

    assert_eq!(pack.category, Some(Category::Thocky));
    assert_eq!(pack.credits, "First line\nSecond line\n");
    let variation = pack.switch.variation();
    assert_eq!((variation.speed, variation.volume), (0.0, 0.2));
}

#[test]
fn unknown_names_are_skipped_with_a_note() {
    let pack = good("unknown-names");
    assert_eq!(pack.category, None);
    let expected = [
        "\"crunchy\"",
        "\"Spacebar\"",
        "\"gamepad\"",
        "\"color\"",
        "\"dwon\"",
    ];
    assert_eq!(pack.notes.len(), expected.len(), "{:?}", pack.notes);
    for name in expected {
        assert!(pack.notes.iter().any(|note| note.contains(name)), "{name}");
    }
    assert!(good("everything").notes.is_empty());
}

#[test]
fn a_pack_can_hold_the_sliders_that_made_it() {
    let pack = good("designed");
    let values = pack.design.unwrap().values();
    assert_eq!(values, [45, 0, 25, 4, 45, 100]);
    assert!(pack.notes.is_empty(), "{:?}", pack.notes);
    assert!(!pack.is_only_its_design(), "it has another sound");
    for name in ["newer-design", "odd-design"] {
        let pack = good(name);
        assert!(pack.design.is_none(), "{name}");
        assert_eq!(pack.notes.len(), 1, "{name}: {:?}", pack.notes);
    }
}

/// Packs come from strangers. Whatever is inside, loading must end with an answer.
#[test]
fn damaged_files_never_crash() {
    let mut random = 1_u32;
    let mut next = move || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random as usize
    };
    let zips = zips("good");
    let click = good("smallest").switch.sounds()[0].samples().len();
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF\x24\x04\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend_from_slice(b"\x80\xBB\0\0\0\x77\x01\0\x02\0\x10\0data\xC0\x03\0\0");
    wav.resize(wav.len() + click * 2, 1);
    assert_eq!(Sound::from_wav(&wav).unwrap().samples().len(), click);

    for path in zips {
        let original = fs::read(path).unwrap();
        for _ in 0..400 {
            let mut bytes = original.clone();
            for _ in 0..=next() % 4 {
                let at = next() % bytes.len();
                bytes[at] = next() as u8;
            }
            let _ = Profile::from_zip(&bytes);
        }
    }
    for _ in 0..4_000 {
        let mut bytes = wav.clone();
        let at = next() % 44;
        bytes[at] = next() as u8;
        let _ = Sound::from_wav(&bytes);
    }
}
