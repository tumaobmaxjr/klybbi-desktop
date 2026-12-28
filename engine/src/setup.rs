//! What the installer asks of Klybbi. Velopack makes the installer, and starts the program
//! with one of its own words after installing, around an update and before uninstalling.
//! It is answered here and not with Velopack's crate, because that has internet code.
//!
//! No windows or messages may show, and the program has to end within 15 seconds.

use crate::{config, input, startup};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
};

const WORDS: &str = "--veloapp-";
const UNINSTALL: &str = "--veloapp-uninstall";
/// Before an update replaces this version.
const REPLACED: &str = "--veloapp-obsolete";

const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// `false` if the installer asks nothing, so Klybbi starts as usual.
pub fn answer(argument: Option<&str>) -> bool {
    if argument == Some(UNINSTALL) {
        // It would save its settings again while it closes.
        close_running_klybbi();
        let _ = startup::set(false);
        if let Ok(folder) = config::folder() {
            config::delete(&folder);
        }
    }
    if argument == Some(REPLACED) {
        // Otherwise the update stops it by force, perhaps while it saves.
        close_running_klybbi();
    }
    argument.is_some_and(|argument| argument.starts_with(WORDS))
}

/// `false` if this program was started from another place, so nothing can update it.
pub fn is_installed() -> bool {
    std::env::current_exe().is_ok_and(|program| {
        let mut folders = program.ancestors().skip(2);
        folders
            .next()
            .is_some_and(|folder| folder.join("Update.exe").exists())
    })
}

fn close_running_klybbi() {
    // SAFETY: only looks for a window and asks it to close. The process handle is valid
    // until it is closed here.
    unsafe {
        let Ok(window) = FindWindowW(input::WINDOW_CLASS, None) else {
            return;
        };
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&raw mut process));
        let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) else {
            return;
        };
        if PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() {
            WaitForSingleObject(process, LONGEST_WAIT.as_millis() as u32);
        }
        let _ = CloseHandle(process);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_start_is_not_a_question_from_the_installer() {
        for argument in [None, Some("--measure"), Some("custard"), Some("a pack.zip")] {
            assert!(!answer(argument));
        }
    }

    // Uninstalling and replacing are left out: they would close the Klybbi that runs on
    // this PC.
    #[test]
    fn klybbi_does_not_start_while_it_is_being_installed() {
        for argument in ["--veloapp-install", "--veloapp-updated"] {
            assert!(answer(Some(argument)));
        }
    }
}
