//! Starting with Windows. Windows itself keeps the list of programs to start, so nothing
//! about it is in Klybbi's settings.

use anyhow::Result;
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

const NAME: PCWSTR = w!("Klybbi");

/// Where Windows has both lists.
const WINDOWS: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
/// The programs that start when the user signs in.
const PROGRAMS: &str = "Run";
/// What the user turned on or off in Task Manager or in Windows' settings. The first byte
/// is odd when it is off.
const CHOICES: &str = "Explorer\\StartupApproved\\Run";

pub fn is_on() -> bool {
    is_on_in(WINDOWS)
}

/// Also changes what the user chose in Task Manager, so only do it when they ask.
pub fn set(on: bool) -> Result<()> {
    set_in(WINDOWS, on)
}

/// `false` if another copy of Klybbi starts, so turning it on chooses this one.
fn is_on_in(root: &str) -> bool {
    let program = read(root, PROGRAMS, RRF_RT_REG_SZ);
    let choice = read(root, CHOICES, RRF_RT_REG_BINARY);
    let turned_off = choice.is_some_and(|bytes| bytes.first().is_some_and(|byte| byte % 2 == 1));
    this_program().is_ok_and(|this| program == Some(this)) && !turned_off
}

fn set_in(root: &str, on: bool) -> Result<()> {
    delete(root, CHOICES)?;
    if !on {
        return delete(root, PROGRAMS);
    }
    let program = this_program()?;
    // SAFETY: all texts are valid during the call, and `program` has as many bytes as it says.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &list(root, PROGRAMS),
            NAME,
            REG_SZ.0,
            Some(program.as_ptr().cast()),
            program.len() as u32,
        )
    }
    .ok()?;
    Ok(())
}

/// The path in quotes, because it can have spaces, as the registry stores text.
fn this_program() -> Result<Vec<u8>> {
    let path = HSTRING::from(std::env::current_exe()?.as_path());
    let quote = u16::from(b'"');
    let text = [&[quote], &*path, &[quote, 0]].concat();
    Ok(text.into_iter().flat_map(u16::to_le_bytes).collect())
}

fn list(root: &str, list: &str) -> HSTRING {
    HSTRING::from(format!("{root}\\{list}"))
}

/// `None` if it is not there, or is something else than expected.
fn read(root: &str, from: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let mut bytes = vec![0; 2_048];
    let mut size = bytes.len() as u32;
    // SAFETY: `size` says how much room there is in `bytes`.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &list(root, from),
            NAME,
            kind,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    bytes.truncate(size as usize);
    result.is_ok().then_some(bytes)
}

fn delete(root: &str, from: &str) -> Result<()> {
    // SAFETY: both texts are valid during the call.
    let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &list(root, from), NAME) };
    if result != ERROR_FILE_NOT_FOUND {
        result.ok()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW};

    /// A place in the registry that Windows doesn't look at. It is removed after the test.
    struct Root(String);

    impl Root {
        fn new(name: &str) -> Self {
            Self(format!(
                "Software\\Klybbi test {} {name}",
                std::process::id()
            ))
        }

        fn write(&self, to: &str, kind: u32, bytes: &[u8]) {
            // SAFETY: all texts are valid during the call, and so are the bytes.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &list(&self.0, to),
                    NAME,
                    kind,
                    Some(bytes.as_ptr().cast()),
                    bytes.len() as u32,
                )
            }
            .ok()
            .unwrap();
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            // SAFETY: the text is valid during the call, and nothing else uses this place.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(self.0.as_str())) };
        }
    }

    #[test]
    fn it_can_be_turned_on_and_off() {
        let root = Root::new("on and off");
        assert!(!is_on_in(&root.0));
        set_in(&root.0, false).unwrap();
        for _ in 0..2 {
            set_in(&root.0, true).unwrap();
            assert!(is_on_in(&root.0));
        }
        set_in(&root.0, false).unwrap();
        assert!(!is_on_in(&root.0));
        assert_eq!(read(&root.0, PROGRAMS, RRF_RT_REG_SZ), None);
    }

    #[test]
    fn task_manager_can_turn_it_off_and_the_menu_on_again() {
        let root = Root::new("task manager");
        set_in(&root.0, true).unwrap();
        for (first, on) in [(2, true), (3, false), (6, true), (7, false)] {
            let mut choice = [0; 12];
            choice[0] = first;
            root.write(CHOICES, REG_BINARY.0, &choice);
            assert_eq!(is_on_in(&root.0), on, "{first}");
        }
        set_in(&root.0, true).unwrap();
        assert!(is_on_in(&root.0));
    }

    #[test]
    fn another_copy_does_not_count() {
        let root = Root::new("another copy");
        let other: Vec<u8> = "\"C:\\Old\\klybbi-engine.exe\"\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        root.write(PROGRAMS, REG_SZ.0, &other);
        assert!(!is_on_in(&root.0));
        set_in(&root.0, true).unwrap();
        assert!(is_on_in(&root.0));
    }
}
