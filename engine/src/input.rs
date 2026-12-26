//! Hears key presses in every program with Raw Input. Never a keyboard hook.
//!
//! Which key was pressed never leaves this file. Only the kind of key does (space, enter,
//! backspace or any other), to choose its sound. Neither may be logged, saved or put in an
//! error message.

use crate::clock;
use anyhow::{Context, Result, ensure};
use klybbi_core::{HeldKeys, KeyKind, Motion};
use std::cell::RefCell;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC_EX, MapVirtualKeyW};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RAWKEYBOARD, RID_INPUT,
    RIDEV_INPUTSINK, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageTime, GetMessageW, MSG,
    RI_KEY_BREAK, RI_KEY_E0, RI_KEY_E1, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT,
    WNDCLASSW,
};
use windows::core::w;

/// `KEYBOARD_OVERRUN_MAKE_CODE`: too many keys are down for the keyboard to tell them apart.
const OVERRUN: u16 = 0xFF;

/// Windows marks the extra codes some keys send, such as arrows with Num Lock on, with this.
const NOT_A_REAL_KEY: u16 = 0xFF;

/// `GetMessageTime` moves in steps of about 16 ms, so shorter waits can't be measured with it.
const SHORTEST_KNOWN_WAIT_MS: u32 = 32;

struct Listener {
    held: HeldKeys,
    on_key: Box<dyn FnMut(KeyKind, Motion, u64)>,
}

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

/// Starts listening on this thread. `on_key` gets each press and release with its time.
/// A held key counts once.
///
/// Call `run_messages` on the same thread afterwards.
pub fn listen(on_key: impl FnMut(KeyKind, Motion, u64) + 'static) -> Result<()> {
    LISTENER.set(Some(Listener {
        held: HeldKeys::default(),
        on_key: Box::new(on_key),
    }));

    // This thread does very little, so it may go before normal programs on a busy PC.
    // SAFETY: the handle always means the current thread. Without the priority it still works.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };

    // SAFETY: asking for the handle of this program itself is always allowed.
    let module = unsafe { GetModuleHandleW(None) }.context("no module handle")?;
    let class_name = w!("KlybbiEngine");
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: module.into(),
        lpszClassName: class_name,
        ..Default::default()
    };
    // SAFETY: `class` is fully set up, and its name and function live as long as the program.
    let atom = unsafe { RegisterClassW(&raw const class) };
    ensure!(atom != 0, "couldn't register the hidden window");

    // The window is never shown. It only receives messages.
    // SAFETY: the class was registered above.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("Klybbi"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
    .context("couldn't create the hidden window")?;

    let keyboards = RAWINPUTDEVICE {
        usUsagePage: 0x01,        // General desktop devices
        usUsage: 0x06,            // Keyboards
        dwFlags: RIDEV_INPUTSINK, // Also while another program is in front
        hwndTarget: window,
    };
    // SAFETY: `keyboards` is valid, and the size matches its type.
    unsafe { RegisterRawInputDevices(&[keyboards], size_of::<RAWINPUTDEVICE>() as u32) }
        .context("couldn't start listening to keyboards")
}

/// Handles window messages until the program ends.
pub fn run_messages() -> Result<()> {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is a valid place to write to.
        match unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 {
            0 => return Ok(()),
            -1 => return Err(windows::core::Error::from_thread()).context("message loop failed"),
            // SAFETY: `message` was just filled in by Windows.
            _ => unsafe { DispatchMessageW(&raw const message) },
        };
    }
}

extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INPUT
        && let Some(event) = read_keyboard(HRAWINPUT(lparam.0 as *mut _))
    {
        LISTENER.with(|listener| {
            if let Ok(mut listener) = listener.try_borrow_mut()
                && let Some(listener) = listener.as_mut()
            {
                listener.handle(&event);
            }
        });
    }
    // SAFETY: passes on exactly what Windows gave us. Windows also cleans up WM_INPUT here.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

struct KeyEvent {
    keyboard: isize,
    data: RAWKEYBOARD,
    time: u64,
}

fn read_keyboard(handle: HRAWINPUT) -> Option<KeyEvent> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: `input` has room for `size` bytes, and Windows never writes more than that.
    let copied = unsafe {
        GetRawInputData(
            handle,
            RID_INPUT,
            Some((&raw mut input).cast()),
            &raw mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if copied == u32::MAX || copied == 0 || input.header.dwType != RIM_TYPEKEYBOARD.0 {
        return None;
    }
    // SAFETY: the type was checked above, so the keyboard part is the one that was filled in.
    let data = unsafe { input.data.keyboard };
    // SAFETY: neither function has any requirements.
    let waited = unsafe { GetTickCount().wrapping_sub(GetMessageTime() as u32) };
    Some(KeyEvent {
        keyboard: input.header.hDevice.0 as isize,
        data,
        time: pressed_at(clock::now(), waited),
    })
}

/// When the key was really pressed, if this thread was too busy to look right away.
fn pressed_at(now: u64, waited_ms: u32) -> u64 {
    if waited_ms > SHORTEST_KNOWN_WAIT_MS {
        now.saturating_sub(u64::from(waited_ms) * 1_000_000)
    } else {
        now
    }
}

impl Listener {
    fn handle(&mut self, event: &KeyEvent) {
        let Some(key) = key_position(&event.data, scan_code) else {
            return;
        };
        let (motion, counts) = if u32::from(event.data.Flags) & RI_KEY_BREAK != 0 {
            (Motion::Up, self.held.release(event.keyboard, key))
        } else {
            let is_new = self.held.press(event.keyboard, key, event.time);
            (Motion::Down, is_new)
        };
        if counts {
            (self.on_key)(kind(key), motion, event.time);
        }
    }
}

/// By key position, so it's the same in every language. Both Enter keys count.
fn kind(key: u32) -> KeyKind {
    match key {
        0x39 => KeyKind::Space,
        0x1C | 0xE01C => KeyKind::Enter,
        0x0E => KeyKind::Backspace,
        _ => KeyKind::Normal,
    }
}

/// A number for the key's place on the keyboard, the same in every language.
/// `None` means that no real key was pressed.
fn key_position(data: &RAWKEYBOARD, scan_code: impl Fn(u16) -> u16) -> Option<u32> {
    let flags = u32::from(data.Flags);
    let extended = flags & RI_KEY_E0 != 0;
    if data.MakeCode == OVERRUN {
        return None;
    }
    if data.VKey == NOT_A_REAL_KEY {
        let extra_shift = extended && matches!(data.MakeCode, 0x2A | 0x36);
        let end_of_pause = !extended && data.MakeCode == 0x45;
        if extra_shift || end_of_pause {
            return None;
        }
    }
    let code = if data.MakeCode != 0 {
        let prefix = if extended {
            0xE000
        } else if flags & RI_KEY_E1 != 0 {
            0xE100
        } else {
            0
        };
        data.MakeCode | prefix
    } else {
        // Some media keys and keys sent by software have no scan code.
        scan_code(data.VKey)
    };
    if code != 0 {
        Some(u32::from(code))
    } else {
        Some(0x1_0000 | u32::from(data.VKey))
    }
}

fn scan_code(virtual_key: u16) -> u16 {
    // SAFETY: this function has no requirements.
    let code = unsafe { MapVirtualKeyW(u32::from(virtual_key), MAPVK_VK_TO_VSC_EX) };
    u16::try_from(code).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(make_code: u16, flags: u32, virtual_key: u16) -> Option<u32> {
        let data = RAWKEYBOARD {
            MakeCode: make_code,
            Flags: flags as u16,
            VKey: virtual_key,
            ..Default::default()
        };
        key_position(&data, |_| 0)
    }

    #[test]
    fn position_does_not_depend_on_the_language() {
        assert_eq!(position(0x10, 0, 0x51), position(0x10, 0, 0x41));
    }

    #[test]
    fn left_and_right_keys_are_different() {
        assert_ne!(position(0x1D, 0, 0x11), position(0x1D, RI_KEY_E0, 0x11));
    }

    #[test]
    fn press_and_release_have_the_same_position() {
        assert_eq!(
            position(0x1D, RI_KEY_E0, 0x11),
            position(0x1D, RI_KEY_E0 | RI_KEY_BREAK, 0x11)
        );
    }

    #[test]
    fn extra_codes_make_no_second_sound() {
        assert_eq!(position(0x2A, RI_KEY_E0, NOT_A_REAL_KEY), None);
        assert_eq!(position(0x36, RI_KEY_E0, NOT_A_REAL_KEY), None);
        assert_eq!(position(0x45, 0, NOT_A_REAL_KEY), None);
        assert_eq!(position(OVERRUN, 0, 0), None);
    }

    #[test]
    fn pause_num_lock_and_shift_still_count() {
        assert!(position(0x1D, RI_KEY_E1, 0x13).is_some());
        assert!(position(0x45, 0, 0x90).is_some());
        assert!(position(0x2A, 0, 0x10).is_some());
    }

    #[test]
    fn unknown_keys_still_count() {
        assert!(position(0, 0, 0xAF).is_some());
        assert!(position(0x5A, 0, NOT_A_REAL_KEY).is_some());
        assert_ne!(position(0, 0, 0xAF), position(0, 0, 0xAE));
    }

    #[test]
    fn special_keys_are_known_by_position() {
        let kind =
            |make_code, flags, virtual_key| kind(position(make_code, flags, virtual_key).unwrap());
        assert_eq!(kind(0x39, 0, 0x20), KeyKind::Space);
        assert_eq!(kind(0x1C, 0, 0x0D), KeyKind::Enter);
        assert_eq!(kind(0x1C, RI_KEY_E0, 0x0D), KeyKind::Enter);
        assert_eq!(kind(0x0E, 0, 0x08), KeyKind::Backspace);
        assert_eq!(kind(0x53, RI_KEY_E0, 0x2E), KeyKind::Normal);
    }

    #[test]
    fn a_long_wait_counts_as_delay() {
        assert_eq!(pressed_at(1_000_000_000, 16), 1_000_000_000);
        assert_eq!(pressed_at(1_000_000_000, 500), 500_000_000);
        assert_eq!(pressed_at(5, 500), 0);
    }
}
