//! Klybbi engine: listens to keys and plays sound, and shows the icon near the clock.

// No console window. Debug builds keep it, to see messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod builtin;
mod clock;
mod config;
mod input;
mod link;
mod mail;
mod output;
mod setup;
mod sounds;
mod startup;
mod switches;
mod tray;

use anyhow::Result;
use app::App;
use audio::Report;
use config::{Saver, Settings};
use mail::{Mail, OPEN_PANEL};
use rtrb::{Consumer, RingBuffer};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, LPARAM, WPARAM};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, MB_ICONERROR, MB_OK,
    MessageBoxW, PostMessageW,
};
use windows::core::{HSTRING, w};

/// Debug builds stop if the audio callback allocates memory.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() {
    if let Err(error) = run() {
        let text = format!("Klybbi can't start: {error:#}");
        if use_terminal() {
            eprintln!("{text}");
        } else {
            show_error(&text);
        }
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    if setup::answer(std::env::args().nth(1).as_deref()) {
        return Ok(());
    }

    let mut measure = false;
    let mut updated = false;
    // The name of a built-in switch, or a sound pack zip.
    let mut switch = None;
    for argument in std::env::args().skip(1) {
        if argument == "--measure" {
            measure = true;
        } else if argument == "--open" {
            updated = true;
        } else {
            switch = Some(argument);
        }
    }

    if open_panel_of_running_klybbi() {
        return Ok(());
    }
    // Otherwise Windows gives wrong places for the icon on screens with larger text.
    // SAFETY: called before any window exists. Without it, everything still works.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    let folder = config::folder()?;
    let mut settings = Settings::load(&folder);
    let mut missing = None;
    let profile = if let Some(switch) = switch {
        settings.switch = match builtin::id(&switch) {
            Some(id) => id.into(),
            // The whole path, so it also works the next time.
            None => std::path::absolute(&switch)?.to_string_lossy().into(),
        };
        switches::load(&settings.switch)?
    } else {
        // The sound pack may have been moved or deleted since the last time.
        switches::load(&settings.switch).or_else(|_| {
            missing = Some(std::mem::replace(
                &mut settings.switch,
                builtin::FIRST.into(),
            ));
            switches::load(&settings.switch)
        })?
    };

    let reports = measure.then(|| {
        use_terminal();
        println!("Switch: {}", profile.name);
        let (sender, receiver) = RingBuffer::new(1024);
        std::thread::spawn(move || print_reports(receiver));
        sender
    });
    let window = input::create_window()?;
    let saver = Saver::start(folder)?;
    let mail = Mail::new(window);
    let mut app = App::new(window, mail, settings, saver, profile, missing, reports)?;
    app.open_panel_if_needed(updated);
    input::listen(window, app)?;
    input::run_messages()
}

/// Klybbi runs once. Starting it again opens the panel of the one that runs.
fn open_panel_of_running_klybbi() -> bool {
    // The handle stays open until the program ends, and that is what others look for.
    // SAFETY: the name is a valid text. `GetLastError` belongs to the call right before it.
    let first = unsafe {
        let _ = CreateMutexW(None, false, w!("Local\\Klybbi"));
        GetLastError() != ERROR_ALREADY_EXISTS
    };
    if first {
        return false;
    }
    // SAFETY: only looks for a window and puts a message in its queue.
    unsafe {
        if let Ok(window) = FindWindowW(input::WINDOW_CLASS, None) {
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&raw mut process));
            let _ = AllowSetForegroundWindow(process);
            let _ = PostMessageW(Some(window), OPEN_PANEL, WPARAM(0), LPARAM(0));
        }
    }
    true
}

/// Shows messages in the terminal that started Klybbi. `false` if there is none.
fn use_terminal() -> bool {
    // SAFETY: has no requirements.
    cfg!(debug_assertions) || unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok()
}

/// Shows a problem in a window, and waits until it closes. Never call it on the main thread
/// while Klybbi runs.
fn show_error(text: &str) {
    // SAFETY: both texts are valid until the window closes.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Klybbi"),
            MB_OK | MB_ICONERROR,
        )
    };
}

/// Shows only how long sounds took, never which keys were pressed.
fn print_reports(mut receiver: Consumer<Report>) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let mut delays = Vec::new();
        let mut gaps = 0;
        while let Ok(report) = receiver.pop() {
            match report {
                Report::Delay(delay) => delays.push(delay),
                Report::Gap => gaps += 1,
            }
        }
        delays.sort_unstable();
        let (Some(best), Some(worst)) = (delays.first(), delays.last()) else {
            continue;
        };
        let ms = |ns: u64| ns as f64 / 1_000_000.0;
        println!(
            "{} sounds, {gaps} gaps. Key to Windows: best {:.1} ms, middle {:.1} ms, worst {:.1} ms",
            delays.len(),
            ms(*best),
            ms(delays[delays.len() / 2]),
            ms(*worst)
        );
    }
}
