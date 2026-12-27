//! License keys. A key holds a number and the buyer's name, and a signature that only the
//! owner of the secret can make. The app has the public half of it, so it can check a key
//! without internet, but nobody can make keys with what is in the app.
//!
//! A key is `KLYBBI-` and these bytes as letters and digits:
//!
//! | Bytes | What |
//! |---|---|
//! | 64 | Ed25519 signature of `MARK` and everything after the signature |
//! | 1 | The version of this format, 1 |
//! | 4 | The number of the key, lowest byte first |
//! | the rest | The buyer's name in UTF-8 |
//!
//! People paid for their keys, so a key that works now must always work, unless it is in
//! `REFUNDED`.

use ed25519_dalek::{SIGNATURE_LENGTH, Signature, Signer, SigningKey, VerifyingKey};

/// Belongs to the secret of the person who sells Klybbi. With another one, no key that was
/// sold works anymore.
const PUBLIC: [u8; 32] = [
    0x01, 0x4E, 0x94, 0x39, 0x65, 0xC0, 0x78, 0x55, 0x8E, 0x2E, 0xFD, 0xD4, 0xB7, 0xF6, 0x4B, 0x69,
    0xE4, 0xE6, 0x7B, 0xEF, 0x93, 0x9D, 0x6D, 0xC4, 0xCD, 0xF7, 0x27, 0x07, 0x59, 0x16, 0x18, 0xAB,
];

/// The numbers of keys whose buyers got their money back. From the next version on, these
/// don't work anymore. Older versions can't know about them.
const REFUNDED: &[u32] = &[];

const START: &str = "KLYBBI";
/// Makes sure that a signature for something else is never a license.
const MARK: &[u8] = b"Klybbi license\0";
const VERSION: u8 = 1;
/// In bytes.
const LONGEST_NAME: usize = 60;
/// Longer than any key, so pasting a whole book is refused at once.
const LONGEST_KEY: usize = 1_000;

/// Without I, L, O and U, which look like others.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License {
    pub number: u32,
    pub name: String,
}

/// `None` if the key is not real or was refunded. Spaces, line breaks and small letters don't matter,
/// because chat apps change those.
pub fn check(key: &str) -> Option<License> {
    check_with(key, &PUBLIC, REFUNDED)
}

fn check_with(key: &str, public: &[u8; 32], refunded: &[u32]) -> Option<License> {
    if key.len() > LONGEST_KEY {
        return None;
    }
    let key: String = key.chars().filter(char::is_ascii_alphanumeric).collect();
    let bytes = from_letters(key.to_ascii_uppercase().strip_prefix(START)?)?;
    let (signature, content) = bytes.split_first_chunk::<SIGNATURE_LENGTH>()?;
    let public = VerifyingKey::from_bytes(public).ok()?;
    let signature = Signature::from_bytes(signature);
    public.verify_strict(&marked(content), &signature).ok()?;

    let (version, content) = content.split_first()?;
    let (number, name) = content.split_first_chunk()?;
    let number = u32::from_le_bytes(*number);
    (*version == VERSION && !refunded.contains(&number)).then_some(License {
        number,
        name: String::from_utf8(name.to_vec()).ok()?,
    })
}

/// The public half of a secret.
pub fn public(secret: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(secret).verifying_key().to_bytes()
}

/// `true` if keys made with this secret work in the app.
pub fn fits(secret: &[u8; 32]) -> bool {
    public(secret) == PUBLIC
}

/// Makes a key. The error says what is wrong with the name.
pub fn make(license: &License, secret: &[u8; 32]) -> Result<String, &'static str> {
    let name = license.name.trim();
    if !name.starts_with(char::is_alphanumeric) {
        return Err("The name has to start with a letter or a digit.");
    }
    if name.chars().any(char::is_control) {
        return Err("The name has a character that can't be shown.");
    }
    if name.len() > LONGEST_NAME {
        return Err("The name is too long.");
    }
    let mut content = vec![VERSION];
    content.extend(license.number.to_le_bytes());
    content.extend(name.as_bytes());
    let signature = SigningKey::from_bytes(secret).sign(&marked(&content));
    let bytes = [signature.to_bytes().as_slice(), &content].concat();
    Ok(format!("{START}-{}", to_letters(&bytes)))
}

fn marked(content: &[u8]) -> Vec<u8> {
    [MARK, content].concat()
}

/// Each letter holds 5 bits.
fn to_letters(bytes: &[u8]) -> String {
    let mut letters = String::new();
    let (mut bits, mut count) = (0_u32, 0);
    for byte in bytes {
        bits = bits << 8 | u32::from(*byte);
        count += 8;
        while count >= 5 {
            count -= 5;
            letters.push(char::from(LETTERS[(bits >> count) as usize % 32]));
        }
    }
    if count > 0 {
        letters.push(char::from(LETTERS[(bits << (5 - count)) as usize % 32]));
    }
    letters
}

fn from_letters(letters: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut bits, mut count) = (0_u32, 0);
    for letter in letters.bytes() {
        // Someone may have typed the key from paper.
        let letter = match letter {
            b'O' => b'0',
            b'I' | b'L' => b'1',
            letter => letter,
        };
        let value = LETTERS.iter().position(|known| *known == letter)?;
        bits = bits << 5 | value as u32;
        count += 5;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: [u8; 32] = [7; 32];

    fn license(number: u32, name: &str) -> License {
        License {
            number,
            name: name.into(),
        }
    }

    fn check(key: &str) -> Option<License> {
        check_with(key, &public(&SECRET), &[])
    }

    #[test]
    fn a_key_says_whose_it_is() {
        for (number, name) in [
            (1, "J"),
            (12, "Juan Dela Cruz"),
            (u32::MAX, "Niño Peña 小明"),
            (3, &"x".repeat(LONGEST_NAME)),
        ] {
            let license = license(number, name);
            let key = make(&license, &SECRET).unwrap();
            assert_eq!(check(&key), Some(license));
        }
    }

    #[test]
    fn a_key_survives_a_chat_app() {
        let license = license(12, "Juan Dela Cruz");
        let key = make(&license, &SECRET).unwrap();
        let (start, end) = key.split_at(50);
        for changed in [
            key.to_lowercase(),
            format!("  {key}\r\n"),
            format!("\"{start}\n{end}\""),
            format!("{start} {end}"),
            key.replace('-', "\u{2011}"),
            key.replacen('0', "O", 1).replacen('1', "l", 1),
        ] {
            assert_eq!(check(&changed).as_ref(), Some(&license), "{changed}");
        }
    }

    #[test]
    fn a_changed_key_is_refused() {
        let key = make(&license(12, "Juan"), &SECRET).unwrap();
        // The last letter can hold bits that mean nothing.
        for place in START.len() + 1..key.len() - 1 {
            let mut changed = key.clone().into_bytes();
            changed[place] = if changed[place] == b'7' { b'8' } else { b'7' };
            let changed = String::from_utf8(changed).unwrap();
            assert_eq!(check(&changed), None, "{changed}");
            assert_eq!(check(&key[..place]), None);
        }
    }

    #[test]
    fn a_key_made_with_another_secret_is_refused() {
        let key = make(&license(12, "Juan"), &[8; 32]).unwrap();
        assert_eq!(check(&key), None);
        assert!(!fits(&SECRET));
    }

    #[test]
    fn a_refunded_key_is_refused() {
        let key = |number| make(&license(number, "Juan"), &SECRET).unwrap();
        let works = |number| check_with(&key(number), &public(&SECRET), &[3, 12]).is_some();
        assert_eq!([3, 4, 11, 12].map(works), [false, true, true, false]);
    }

    #[test]
    fn nonsense_is_refused() {
        for text in [
            "", "KLYBBI", "KLYBBI-", "KLYBBI-0", "hello", "🔑", "KLYBBI-U",
        ] {
            assert_eq!(check(text), None);
        }
        assert_eq!(check(&format!("KLYBBI-{}", "0".repeat(150))), None);
        assert_eq!(check(&"KLYBBI".repeat(10_000)), None);
    }

    #[test]
    fn a_name_has_to_be_a_name() {
        for name in ["", "  ", "=1+1", "Ju\nan", &"é".repeat(31)] {
            assert!(make(&license(1, name), &SECRET).is_err(), "{name}");
        }
    }

    /// Never change this key. If this test fails, the keys that people bought don't work.
    #[test]
    fn old_keys_still_work() {
        let key = "KLYBBI-ES7RPGWDXT80850T9FPXBV01HW6T2WKGJHX73YN7TGYMJ6NQW3ME7W6R8RVR\
                   BV1QD1J951F4N41RAT9F0AW3ABWT2WGF0DN1SZH4Y1G104000021DSGJ0MV1DST6YWR";
        assert_eq!(check(key), Some(license(1, "Ana Santos")));
    }
}
