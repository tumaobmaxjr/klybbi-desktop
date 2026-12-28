//! Puts the window beside the tray icon, on any screen and with any text size.

use klybbi_link::Place;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, SystemParametersInfoW,
};
use windows::core::BOOL;

/// Between the panel and the edges of the screen.
const AWAY: f32 = 12.0;

#[derive(Clone, Copy)]
pub struct Window(HWND);

impl Window {
    pub fn of(handle: &impl HasWindowHandle) -> Option<Self> {
        match handle.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(window) => Some(Self(HWND(window.hwnd.get() as *mut _))),
            _ => None,
        }
    }

    /// Moves and resizes in one step, so nothing jumps. `width` and `height` are in points,
    /// and `scale` says how many pixels a point has.
    pub fn place(self, icon: Option<Place>, width: f32, height: f32, scale: f32) {
        let Some(free) = free_part_of_screen(icon) else {
            return;
        };
        let pixels = |points: f32| (points * scale).round() as i32;
        let (width, height) = (pixels(width), pixels(height));
        let (left, top) = beside(icon, free, (width, height), pixels(AWAY));
        // SAFETY: the window belongs to this thread.
        let _ = unsafe {
            SetWindowPos(
                self.0,
                None,
                left,
                top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    /// Round corners and a thin line, on Windows 11. `false` if Windows can't do it.
    pub fn round(self, [red, green, blue]: [u8; 3]) -> bool {
        let line = COLORREF(u32::from_le_bytes([red, green, blue, 0]));
        let corners = DWMWCP_ROUND;
        // SAFETY: each value lives through its call, and the sizes match their types.
        unsafe {
            DwmSetWindowAttribute(
                self.0,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const corners).cast(),
                size_of_val(&corners) as u32,
            )
            .and_then(|()| {
                DwmSetWindowAttribute(
                    self.0,
                    DWMWA_BORDER_COLOR,
                    (&raw const line).cast(),
                    size_of_val(&line) as u32,
                )
            })
            .is_ok()
        }
    }
}

/// "Animation effects" in the settings of Windows.
pub fn animations() -> bool {
    let mut on = BOOL::from(true);
    // SAFETY: Windows writes a `BOOL` for this question. If it can't, `on` stays true.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            Default::default(),
        )
    };
    on.as_bool()
}

/// The screen with the icon, without its taskbar.
fn free_part_of_screen(icon: Option<Place>) -> Option<Place> {
    let at = icon.map_or(POINT::default(), |icon| {
        let (x, y) = middle(icon);
        POINT { x, y }
    });
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid place to write to, and says its own size.
    let found = unsafe {
        let screen = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(screen, &raw mut info)
    };
    let RECT {
        left,
        top,
        right,
        bottom,
    } = info.rcWork;
    found.as_bool().then_some(Place {
        left,
        top,
        right,
        bottom,
    })
}

fn middle(place: Place) -> (i32, i32) {
    (
        i32::midpoint(place.left, place.right),
        i32::midpoint(place.top, place.bottom),
    )
}

/// The top left corner for a window of this size: centered on the icon, and moved until it
/// is completely in the free part of the screen. So it works with a taskbar on any side.
/// Without an icon, or with one in the pop-up of hidden icons, it is the corner by the clock.
fn beside(icon: Option<Place>, free: Place, (width, height): (i32, i32), away: i32) -> (i32, i32) {
    let (highest_x, highest_y) = (free.right - away - width, free.bottom - away - height);
    let (x, y) = icon.map_or((highest_x, highest_y), |icon| {
        let (x, y) = middle(icon);
        let in_pop_up = x >= free.left && x < free.right && y >= free.top && y < free.bottom;
        if in_pop_up {
            (highest_x, highest_y)
        } else {
            (x - width / 2, y - height / 2)
        }
    });
    // If the screen is too small, the top left stays visible.
    (
        x.min(highest_x)
            .max(free.left + away.min(free.right - free.left - width).max(0)),
        y.min(highest_y)
            .max(free.top + away.min(free.bottom - free.top - height).max(0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (360, 400);

    fn place(left: i32, top: i32, right: i32, bottom: i32) -> Place {
        Place {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn opens_above_a_taskbar_at_the_bottom() {
        let free = place(0, 0, 1920, 1032);
        let icon = place(1700, 1040, 1724, 1072);
        assert_eq!(beside(Some(icon), free, SIZE, 12), (1532, 620));
        let icon = place(1888, 1040, 1912, 1072);
        assert_eq!(beside(Some(icon), free, SIZE, 12), (1548, 620));
    }

    #[test]
    fn opens_beside_a_taskbar_on_any_other_side() {
        let top = (place(0, 48, 1920, 1080), place(1700, 8, 1724, 40));
        assert_eq!(beside(Some(top.1), top.0, SIZE, 12), (1532, 60));
        let left = (place(48, 0, 1920, 1080), place(8, 1000, 40, 1024));
        assert_eq!(beside(Some(left.1), left.0, SIZE, 12), (60, 668));
        let right = (place(0, 0, 1872, 1080), place(1880, 1000, 1912, 1024));
        assert_eq!(beside(Some(right.1), right.0, SIZE, 12), (1500, 668));
    }

    #[test]
    fn opens_on_a_second_screen_to_the_left() {
        let free = place(-1280, 0, 0, 984);
        let icon = place(-200, 990, -176, 1014);
        assert_eq!(beside(Some(icon), free, SIZE, 12), (-372, 572));
    }

    #[test]
    fn opens_in_the_corner_without_an_icon_or_from_the_hidden_icons() {
        let free = place(0, 0, 1920, 1032);
        assert_eq!(beside(None, free, SIZE, 12), (1548, 620));
        let hidden = place(1600, 940, 1624, 964);
        assert_eq!(beside(Some(hidden), free, SIZE, 12), (1548, 620));
    }

    #[test]
    fn a_screen_that_is_too_small_shows_the_top() {
        let free = place(0, 0, 340, 380);
        assert_eq!(beside(None, free, SIZE, 12), (0, 0));
    }
}
