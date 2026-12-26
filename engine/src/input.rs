//! Hears key presses in every program with Raw Input. Never a keyboard hook.
//!
//! Which key was pressed is used at that moment to choose a sound, and stays on this
//! thread. The audio thread only hears which sound to play. A key must never be logged,
//! saved or put in an error message, so `Key` can't even be printed.

use crate::clock;
use anyhow::{Context, Result, ensure};
use klybbi_core::{HeldKeys, Key, Motion};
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
use windows::core::{PCWSTR, w};

/// `KEYBOARD_OVERRUN_MAKE_CODE`: too many keys are down for the keyboard to tell them apart.
const OVERRUN: u16 = 0xFF;

/// Windows marks the extra codes some keys send, such as arrows with Num Lock on, with this.
const NOT_A_REAL_KEY: u16 = 0xFF;

/// `GetMessageTime` moves in steps of about 16 ms, so shorter waits can't be measured with it.
const SHORTEST_KNOWN_WAIT_MS: u32 = 32;

/// What the hidden window hears.
pub trait Handler {
    /// Each press and release with its time. A held key counts once. The key is `None` if
    /// it isn't in our list.
    fn key(&mut self, key: Option<Key>, motion: Motion, time: u64);

    /// Any other message to the window. Must return quickly, because keys wait for it.
    fn message(&mut self, message: u32, wparam: usize);
}

/// Another start of Klybbi finds this one by the name of its window.
pub const WINDOW_CLASS: PCWSTR = w!("KlybbiEngine");

struct Listener {
    held: HeldKeys,
    handler: Box<dyn Handler>,
}

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

/// Creates the hidden window that receives all messages.
pub fn create_window() -> Result<HWND> {
    // SAFETY: asking for the handle of this program itself is always allowed.
    let module = unsafe { GetModuleHandleW(None) }.context("no module handle")?;
    let class_name = WINDOW_CLASS;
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
    unsafe {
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
    .context("couldn't create the hidden window")
}

/// Starts listening on this thread, with the window from `create_window`.
///
/// Call `run_messages` on the same thread afterwards.
pub fn listen(window: HWND, handler: impl Handler + 'static) -> Result<()> {
    LISTENER.set(Some(Listener {
        held: HeldKeys::default(),
        handler: Box::new(handler),
    }));

    // This thread does very little, so it may go before normal programs on a busy PC.
    // SAFETY: the handle always means the current thread. Without the priority it still works.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };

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

/// Handles window messages until the program ends. Then it drops the handler, which saves
/// the settings.
pub fn run_messages() -> Result<()> {
    let mut message = MSG::default();
    let result = loop {
        // SAFETY: `message` is a valid place to write to.
        match unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 {
            0 => break Ok(()),
            -1 => break Err(windows::core::Error::from_thread()).context("message loop failed"),
            // SAFETY: `message` was just filled in by Windows.
            _ => unsafe { DispatchMessageW(&raw const message) },
        };
    };
    drop(LISTENER.take());
    result
}

fn with_listener(act: impl FnOnce(&mut Listener)) {
    LISTENER.with(|listener| {
        if let Ok(mut listener) = listener.try_borrow_mut()
            && let Some(listener) = listener.as_mut()
        {
            act(listener);
        }
    });
}

extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INPUT {
        if let Some(event) = read_keyboard(HRAWINPUT(lparam.0 as *mut _)) {
            with_listener(|listener| listener.handle(&event));
        }
    } else {
        with_listener(|listener| listener.handler.message(message, wparam.0));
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
        let Some(position) = key_position(&event.data, scan_code) else {
            return;
        };
        let (motion, counts) = if u32::from(event.data.Flags) & RI_KEY_BREAK != 0 {
            (Motion::Up, self.held.release(event.keyboard, position))
        } else {
            let is_new = self.held.press(event.keyboard, position, event.time);
            (Motion::Down, is_new)
        };
        if counts {
            self.handler.key(key(position), motion, event.time);
        }
    }
}

/// The key at this position. The numbers are the same for every keyboard and language.
fn key(position: u32) -> Option<Key> {
    const LETTERS_AND_SYMBOLS: [&str; 52] = [
        "Digit1",
        "Digit2",
        "Digit3",
        "Digit4",
        "Digit5",
        "Digit6",
        "Digit7",
        "Digit8",
        "Digit9",
        "Digit0",
        "Minus",
        "Equal",
        "Backspace",
        "Tab",
        "KeyQ",
        "KeyW",
        "KeyE",
        "KeyR",
        "KeyT",
        "KeyY",
        "KeyU",
        "KeyI",
        "KeyO",
        "KeyP",
        "BracketLeft",
        "BracketRight",
        "Enter",
        "ControlLeft",
        "KeyA",
        "KeyS",
        "KeyD",
        "KeyF",
        "KeyG",
        "KeyH",
        "KeyJ",
        "KeyK",
        "KeyL",
        "Semicolon",
        "Quote",
        "Backquote",
        "ShiftLeft",
        "Backslash",
        "KeyZ",
        "KeyX",
        "KeyC",
        "KeyV",
        "KeyB",
        "KeyN",
        "KeyM",
        "Comma",
        "Period",
        "Slash",
    ];
    const F1_TO_F10: [&str; 10] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"];
    const NUMPAD: [&str; 13] = [
        "Numpad7",
        "Numpad8",
        "Numpad9",
        "NumpadSubtract",
        "Numpad4",
        "Numpad5",
        "Numpad6",
        "NumpadAdd",
        "Numpad1",
        "Numpad2",
        "Numpad3",
        "Numpad0",
        "NumpadDecimal",
    ];
    const F13_TO_F23: [&str; 11] = [
        "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23",
    ];
    let name = match position {
        0x01 => "Escape",
        0x02..=0x35 => LETTERS_AND_SYMBOLS[position as usize - 0x02],
        0x36 | 0xE036 => "ShiftRight",
        0x37 => "NumpadMultiply",
        0x38 => "AltLeft",
        0x39 => "Space",
        0x3A => "CapsLock",
        0x3B..=0x44 => F1_TO_F10[position as usize - 0x3B],
        0x45 | 0xE045 => "NumLock",
        0x46 => "ScrollLock",
        0x47..=0x53 => NUMPAD[position as usize - 0x47],
        0x54 | 0xE037 => "PrintScreen",
        0x56 => "IntlBackslash",
        0x57 => "F11",
        0x58 => "F12",
        0x59 => "NumpadEqual",
        0x64..=0x6E => F13_TO_F23[position as usize - 0x64],
        0x73 => "IntlRo",
        0x76 => "F24",
        0x7D => "IntlYen",
        0x7E => "NumpadComma",
        0xE010 => "MediaTrackPrevious",
        0xE019 => "MediaTrackNext",
        0xE01C => "NumpadEnter",
        0xE01D => "ControlRight",
        0xE020 => "AudioVolumeMute",
        0xE021 => "LaunchApp2",
        0xE022 => "MediaPlayPause",
        0xE024 => "MediaStop",
        0xE02E => "AudioVolumeDown",
        0xE030 => "AudioVolumeUp",
        0xE032 => "BrowserHome",
        0xE035 => "NumpadDivide",
        0xE038 => "AltRight",
        0xE046 | 0xE11D => "Pause",
        0xE047 => "Home",
        0xE048 => "ArrowUp",
        0xE049 => "PageUp",
        0xE04B => "ArrowLeft",
        0xE04D => "ArrowRight",
        0xE04F => "End",
        0xE050 => "ArrowDown",
        0xE051 => "PageDown",
        0xE052 => "Insert",
        0xE053 => "Delete",
        0xE05B => "MetaLeft",
        0xE05C => "MetaRight",
        0xE05D => "ContextMenu",
        0xE065 => "BrowserSearch",
        0xE066 => "BrowserFavorites",
        0xE067 => "BrowserRefresh",
        0xE068 => "BrowserStop",
        0xE069 => "BrowserForward",
        0xE06A => "BrowserBack",
        0xE06B => "LaunchApp1",
        0xE06C => "LaunchMail",
        0xE06D => "MediaSelect",
        _ => return None,
    };
    Key::from_name(name)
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
    let code = u16::try_from(code).unwrap_or(0);
    // Page Up to Down, Insert and Delete. Windows gives these the place of the same
    // key on the numpad, without the mark that tells them apart.
    let navigation = matches!(virtual_key, 0x21..=0x28 | 0x2D | 0x2E);
    if navigation && code != 0 {
        code | 0xE000
    } else {
        code
    }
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
    fn every_key_in_our_list_has_exactly_one_place() {
        let found: Vec<Key> = (0..=0xE1FF).filter_map(key).collect();
        for known in Key::all() {
            assert!(found.contains(&known));
        }
        // Right Shift, Num Lock, Print Screen and Pause can each send two codes.
        assert_eq!(found.len(), Key::all().count() + 4);
    }

    /// Asks Windows itself for the position of keys that are the same in every language.
    #[test]
    fn positions_match_windows() {
        use windows::Win32::UI::Input::KeyboardAndMouse as vk;
        for (virtual_key, name) in [
            (vk::VK_SPACE, "Space"),
            (vk::VK_RETURN, "Enter"),
            (vk::VK_BACK, "Backspace"),
            (vk::VK_TAB, "Tab"),
            (vk::VK_ESCAPE, "Escape"),
            (vk::VK_CAPITAL, "CapsLock"),
            (vk::VK_LSHIFT, "ShiftLeft"),
            (vk::VK_RSHIFT, "ShiftRight"),
            (vk::VK_LCONTROL, "ControlLeft"),
            (vk::VK_RCONTROL, "ControlRight"),
            (vk::VK_LMENU, "AltLeft"),
            (vk::VK_RMENU, "AltRight"),
            (vk::VK_LWIN, "MetaLeft"),
            (vk::VK_RWIN, "MetaRight"),
            (vk::VK_APPS, "ContextMenu"),
            (vk::VK_LEFT, "ArrowLeft"),
            (vk::VK_UP, "ArrowUp"),
            (vk::VK_RIGHT, "ArrowRight"),
            (vk::VK_DOWN, "ArrowDown"),
            (vk::VK_INSERT, "Insert"),
            (vk::VK_DELETE, "Delete"),
            (vk::VK_HOME, "Home"),
            (vk::VK_END, "End"),
            (vk::VK_PRIOR, "PageUp"),
            (vk::VK_NEXT, "PageDown"),
            (vk::VK_F1, "F1"),
            (vk::VK_F10, "F10"),
            (vk::VK_F11, "F11"),
            (vk::VK_F12, "F12"),
            (vk::VK_F13, "F13"),
            (vk::VK_F23, "F23"),
            (vk::VK_F24, "F24"),
            (vk::VK_ADD, "NumpadAdd"),
            (vk::VK_DIVIDE, "NumpadDivide"),
            (vk::VK_VOLUME_UP, "AudioVolumeUp"),
            (vk::VK_VOLUME_DOWN, "AudioVolumeDown"),
            (vk::VK_VOLUME_MUTE, "AudioVolumeMute"),
            (vk::VK_MEDIA_PLAY_PAUSE, "MediaPlayPause"),
            (vk::VK_MEDIA_NEXT_TRACK, "MediaTrackNext"),
            (vk::VK_BROWSER_BACK, "BrowserBack"),
        ] {
            let position = u32::from(scan_code(virtual_key.0));
            assert!(
                key(position) == Key::from_name(name),
                "{name} is at {position:#x}"
            );
        }
    }

    #[test]
    fn a_long_wait_counts_as_delay() {
        assert_eq!(pressed_at(1_000_000_000, 16), 1_000_000_000);
        assert_eq!(pressed_at(1_000_000_000, 500), 500_000_000);
        assert_eq!(pressed_at(5, 500), 0);
    }
}
