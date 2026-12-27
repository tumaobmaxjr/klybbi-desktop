//! The icon near the clock and its right-click menu.

use crate::app::News;
use crate::mail::Mail;
use anyhow::{Context, Result};
use klybbi_link::Place;
use std::sync::Arc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
use windows::core::w;

const MUTE: &str = "mute";
const MUTE_FOR_AN_HOUR: &str = "hour";
const RELEASE_SOUNDS: &str = "release";
const START_WITH_WINDOWS: &str = "startup";
const LOOK_FOR_UPDATES: &str = "updates";
const EXIT: &str = "exit";

/// Dark and light from section 17 of the plan.
const DARK: [u8; 3] = [0x18, 0x18, 0x1A];
const LIGHT: [u8; 3] = [0xF2, 0xF2, 0xF3];

pub struct Tray {
    icon: TrayIcon,
    owner: MenuItem,
    mute: MenuItem,
    mute_for_an_hour: MenuItem,
    release_sounds: CheckMenuItem,
    start_with_windows: CheckMenuItem,
    look_for_updates: CheckMenuItem,
    /// What the icon shows now: a dark taskbar, sounding, the switch and the license's owner.
    shown: Option<(bool, bool, String, Option<String>)>,
}

impl Tray {
    pub fn new(
        news: &Mail<News>,
        release_sounds: bool,
        start_with_windows: bool,
        look_for_updates: bool,
    ) -> Result<Self> {
        let owner = MenuItem::new("", false, None);
        let mute = MenuItem::with_id(MUTE, "Mute", true, None);
        let mute_for_an_hour = MenuItem::with_id(MUTE_FOR_AN_HOUR, "Mute for 1 hour", true, None);
        let release_sounds =
            CheckMenuItem::with_id(RELEASE_SOUNDS, "Release sounds", true, release_sounds, None);
        let start_with_windows = CheckMenuItem::with_id(
            START_WITH_WINDOWS,
            "Start with Windows",
            true,
            start_with_windows,
            None,
        );
        let look_for_updates = CheckMenuItem::with_id(
            LOOK_FOR_UPDATES,
            "Look for updates",
            true,
            look_for_updates,
            None,
        );
        let exit = MenuItem::with_id(EXIT, "Exit", true, None);
        let menu = Menu::with_items(&[
            &owner,
            &PredefinedMenuItem::separator(),
            &mute,
            &mute_for_an_hour,
            &PredefinedMenuItem::separator(),
            &release_sounds,
            &start_with_windows,
            &look_for_updates,
            &PredefinedMenuItem::separator(),
            &exit,
        ])?;

        let mail = news.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            match event.id().as_ref() {
                MUTE => mail.send(News::Mute),
                MUTE_FOR_AN_HOUR => mail.send(News::MuteForAnHour),
                RELEASE_SOUNDS => mail.send(News::ReleaseSounds),
                START_WITH_WINDOWS => mail.send(News::StartWithWindows),
                LOOK_FOR_UPDATES => mail.send(News::LookForUpdates),
                EXIT => mail.send(News::Exit),
                _ => {}
            }
        })));
        let mail = news.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state,
                ..
            } = event
            {
                mail.send(match button_state {
                    MouseButtonState::Down => News::IconDown,
                    MouseButtonState::Up => News::IconUp(place(&rect)),
                });
            }
        }));

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Klybbi")
            .with_icon(picture(taskbar_is_dark(), true)?)
            .build()
            .context("couldn't show the icon near the clock")?;
        Ok(Self {
            icon,
            owner,
            mute,
            mute_for_an_hour,
            release_sounds,
            start_with_windows,
            look_for_updates,
            shown: None,
        })
    }

    /// `sounding` is false when Klybbi is off or muted, or has no `owner`, which is the
    /// name in the license key.
    pub fn show(&mut self, sounding: bool, switch: &str, owner: Option<&str>) {
        let dark = taskbar_is_dark();
        let show = Some((dark, sounding, switch.to_owned(), owner.map(Into::into)));
        if self.shown == show {
            return;
        }
        self.shown = show;
        self.owner.set_text(match owner {
            // One & would underline the next letter.
            Some(name) => format!("Licensed to {}", name.replace('&', "&&")),
            None => "No license key yet".into(),
        });
        let muted = owner.is_some() && !sounding;
        self.mute.set_text(if muted { "Unmute" } else { "Mute" });
        self.mute.set_enabled(owner.is_some());
        self.mute_for_an_hour.set_enabled(sounding);
        let tooltip = if sounding {
            format!("Klybbi: {switch}")
        } else if owner.is_none() {
            "Klybbi: needs a license key".into()
        } else {
            "Klybbi: muted".into()
        };
        // Without these, the icon still works.
        let _ = self.icon.set_tooltip(Some(tooltip));
        if let Ok(picture) = picture(dark, sounding) {
            let _ = self.icon.set_icon(Some(picture));
        }
    }

    /// The check mark in the menu.
    pub fn show_release_sounds(&self, on: bool) {
        self.release_sounds.set_checked(on);
    }

    /// What the check mark says. A click has already changed it.
    pub fn starts_with_windows(&self) -> bool {
        self.start_with_windows.is_checked()
    }

    pub fn show_start_with_windows(&self, on: bool) {
        self.start_with_windows.set_checked(on);
    }

    /// What the check mark says. A click has already changed it.
    pub fn looks_for_updates(&self) -> bool {
        self.look_for_updates.is_checked()
    }

    pub fn place(&self) -> Option<Place> {
        self.icon.rect().as_ref().map(place)
    }
}

fn place(rect: &Rect) -> Place {
    let (left, top) = (rect.position.x as i32, rect.position.y as i32);
    Place {
        left,
        top,
        right: left + rect.size.width as i32,
        bottom: top + rect.size.height as i32,
    }
}

fn picture(dark: bool, sounding: bool) -> Result<Icon> {
    // SAFETY: only reads a number.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 256) as u32;
    Ok(Icon::from_rgba(draw(size, dark, sounding), size, size)?)
}

fn taskbar_is_dark() -> bool {
    let mut light = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `light` has room for the number that is asked for, and `size` says so.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&raw mut size),
        )
    };
    result.is_ok() && light == 0
}

/// The mascot: left, top, right and bottom, how round it is above and how round it is below.
/// The numbers are those of `installer/pictures.py`, and 0, 0 is the middle of its bottom.
const BODY: Shape = [-27.0, -43.0, 27.0, 0.0, 27.0, 9.0];
/// One eye. The other one mirrors it.
const EYE: Shape = [6.5, -25.5, 12.5, -14.5, 3.0, 3.0];
const CLOSED_EYE: Shape = [4.7, -21.5, 14.3, -17.5, 2.0, 2.0];
/// How wide the icon is in these numbers.
const WIDTH: f32 = 57.0;

type Shape = [f32; 6];

/// The mascot. Its eyes are holes. When muted, it is paler and its eyes are closed.
fn draw(size: u32, dark: bool, sounding: bool) -> Vec<u8> {
    /// Each pixel is checked at 8 x 8 places, so the edges look smooth.
    const FINE: u32 = 8;
    let [red, green, blue] = if dark { LIGHT } else { DARK };
    let (eye, strength) = if sounding {
        (EYE, 255)
    } else {
        (CLOSED_EYE, 115)
    };
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let filled = (0..FINE * FINE).filter(|place| {
                // From the middle of the icon.
                let at = |pixel: u32, step: u32| {
                    let part = (pixel as f32 + (step as f32 + 0.5) / FINE as f32) / size as f32;
                    (part - 0.5) * WIDTH
                };
                let (x, y) = (at(x, place % FINE), at(y, place / FINE) + BODY[1] / 2.0);
                is_in(x, y, BODY) && !is_in(x.abs(), y, eye)
            });
            let opacity = strength * filled.count() as u32 / (FINE * FINE);
            pixels.extend([red, green, blue, opacity as u8]);
        }
    }
    pixels
}

fn is_in(x: f32, y: f32, [left, top, right, bottom, above, below]: Shape) -> bool {
    // How far it is outside the middles of the round corners.
    let (radius, dy) = if y < top + above {
        (above, top + above - y)
    } else {
        (below, (y - bottom + below).max(0.0))
    };
    let dx = (left + radius - x).max(x - right + radius).max(0.0);
    let inside = x >= left && x <= right && y >= top && y <= bottom;
    inside && dx * dx + dy * dy <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_round_at_the_corners_and_filled_in_the_middle() {
        for size in [16, 20, 24, 32] {
            let pixels = draw(size, true, true);
            assert_eq!(pixels.len() as u32, size * size * 4);
            let opacity = |x: u32, y: u32| pixels[((y * size + x) * 4 + 3) as usize];
            assert_eq!(opacity(0, 0), 0);
            assert_eq!(opacity(size / 2, size / 2), 255);
        }
    }

    #[test]
    fn the_sides_of_the_mascot_are_smooth() {
        let pixels = draw(64, true, true);
        // From the top down to where the lower corners start.
        let rows = pixels.chunks(64 * 4).skip(8).take(38);
        let starts = rows.map(|row| row.chunks(4).position(|pixel| pixel[3] > 127));
        let starts: Vec<_> = starts.map(Option::unwrap).collect();
        assert!(
            starts.is_sorted_by(|above, below| above >= below),
            "{starts:?}"
        );
    }

    #[test]
    fn it_closes_its_eyes_when_muted() {
        // The number of pixels above each other that show the taskbar through an eye.
        let height = |sounding| {
            let pixels = draw(32, true, sounding);
            let opacity = |y: usize| pixels[(y * 32 + 21) * 4 + 3];
            let body = opacity(26);
            (10..26).filter(|y| opacity(*y) < body / 2).count()
        };
        assert_eq!((height(true), height(false)), (6, 2));
    }

    #[test]
    fn a_muted_icon_is_paler() {
        let middle = |sounding| draw(16, false, sounding)[(8 * 16 + 8) * 4 + 3];
        assert!(middle(false) < middle(true) / 2);
    }
}
