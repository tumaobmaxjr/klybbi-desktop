//! Brings news from other threads, the tray icon and its menu to the main thread.

use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// The window message that says "there is news".
pub const NEWS: u32 = WM_APP + 1;

/// The window message from a second start of Klybbi, which asks this one to open its panel.
pub const OPEN_PANEL: u32 = WM_APP + 2;

pub struct Mail<T> {
    news: Sender<T>,
    /// The hidden window. A number, because Windows handles can't move between threads.
    window: isize,
}

impl<T> Clone for Mail<T> {
    fn clone(&self) -> Self {
        Self {
            news: self.news.clone(),
            window: self.window,
        }
    }
}

impl<T> Mail<T> {
    pub fn new(window: HWND) -> (Self, Receiver<T>) {
        let (news, inbox) = channel();
        let window = window.0 as isize;
        (Self { news, window }, inbox)
    }

    /// Never waits.
    pub fn send(&self, news: T) {
        if self.news.send(news).is_ok() {
            let window = HWND(self.window as *mut _);
            // SAFETY: only puts a message in a queue. If the window is gone, it does nothing.
            let _ = unsafe { PostMessageW(Some(window), NEWS, WPARAM(0), LPARAM(0)) };
        }
    }
}
