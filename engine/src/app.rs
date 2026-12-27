//! Ties everything together on the main thread: keys, sound, settings, the icon and the
//! panel. Nothing here may wait, because the next key would wait too.

use crate::audio::Audio;
use crate::config::{Saver, Settings};
use crate::input::Handler;
use crate::link::{Panel, look_for_updates};
use crate::mail::{Mail, NEWS, OPEN_PANEL};
use crate::tray::Tray;
use crate::{clock, setup, startup, switches};
use anyhow::Result;
use klybbi_core::{Key, Motion, Profile, Touch};
use klybbi_license::License;
use klybbi_link::{Place, State, SwitchInfo, ToEngine, ToPanel, Version};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, PostQuitMessage, SetTimer, WM_CLOSE, WM_ENDSESSION, WM_SETTINGCHANGE, WM_TIMER,
};

const PREVIEW_TIMER: usize = 1;
const HOUR_TIMER: usize = 2;
const HOUR_MS: u32 = 60 * 60 * 1_000;
const UPDATE_TIMER: usize = 3;
/// After Windows starts, the internet may need a moment.
const FIRST_LOOK_MS: u32 = 60 * 1_000;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The time between two steps of a preview.
const PREVIEW_STEP_MS: u32 = 75;

/// The volume slider has stopped if it doesn't move for this long.
const SLIDER_STOPPED_MS: u32 = 150;

type Step = (&'static str, Motion);

/// What a new switch plays when it is chosen. These keys are always the same, so it says
/// nothing about typing.
const PREVIEW: &[Step] = &[
    ("KeyA", Motion::Down),
    ("KeyA", Motion::Up),
    ("KeyS", Motion::Down),
    ("KeyS", Motion::Up),
    ("KeyD", Motion::Down),
    ("KeyD", Motion::Up),
    ("Space", Motion::Down),
    ("Space", Motion::Up),
];

/// One press, to hear a new volume.
const SAMPLE: &[Step] = &[("KeyA", Motion::Down), ("KeyA", Motion::Up)];

/// A click on the icon takes the focus from an open panel, which closes it. So a panel
/// that closed this recently was still open when the click began.
const SAME_CLICK: Duration = Duration::from_millis(150);

/// What other threads, the icon and its menu tell the main thread.
pub enum News {
    IconDown,
    IconUp(Place),
    Mute,
    MuteForAnHour,
    ReleaseSounds,
    StartWithWindows,
    LookForUpdates,
    /// The newest version that is not this one, or empty.
    Newest(String),
    Exit,
    /// A switch that was picked in the panel is ready.
    Loaded(String, Box<Profile>),
    FromPanel(ToEngine),
    PanelClosed(u64),
}

pub struct App {
    window: HWND,
    news: Mail<News>,
    inbox: Receiver<News>,
    settings: Settings,
    saver: Option<Saver>,
    /// Without one, Klybbi makes no sound.
    license: Option<License>,
    muted_for_now: bool,
    gain: f32,
    touch: Touch,
    audio: Audio,
    tray: Tray,
    switches: Vec<SwitchInfo>,
    panel: Option<(u64, Panel)>,
    panels_opened: u64,
    panel_closed: Option<Instant>,
    open_at_click: bool,
    /// What is left of the preview.
    preview: &'static [Step],
}

impl App {
    pub fn new(
        window: HWND,
        (news, inbox): (Mail<News>, Receiver<News>),
        settings: Settings,
        saver: Saver,
        profile: Profile,
        measure: Option<rtrb::Producer<crate::audio::Report>>,
    ) -> Result<Self> {
        let mut switches = switches::built_in()?;
        if !switches.iter().any(|switch| switch.id == settings.switch) {
            switches.push(switches::info(&settings.switch, &profile));
        }
        let switch = Arc::new(profile.switch);
        let mut app = Self {
            window,
            tray: Tray::new(
                &news,
                settings.release_sounds,
                startup::is_on(),
                settings.look_for_updates,
            )?,
            news,
            inbox,
            gain: settings.gain(),
            license: klybbi_license::check(&settings.license),
            settings,
            saver: Some(saver),
            muted_for_now: false,
            touch: Touch::new(Arc::clone(&switch), clock::now()),
            audio: Audio::start(switch, measure)?,
            switches,
            panel: None,
            panels_opened: 0,
            panel_closed: None,
            open_at_click: false,
            preview: &[],
        };
        app.show_icon();
        if setup::is_installed() {
            app.set_timer(UPDATE_TIMER, FIRST_LOOK_MS);
        }
        Ok(app)
    }

    /// New users see where Klybbi lives, and where to enter their license key. After an update
    /// (`updated`), people see that it worked.
    pub fn open_panel_if_needed(&mut self, updated: bool) {
        if updated || !self.settings.welcomed || self.license.is_none() {
            self.settings.welcomed = true;
            self.save();
            self.open_panel(None);
        }
    }

    /// Once a day. Without internet, it tries again after an hour.
    fn look_for_updates(&self) {
        if self.settings.look_for_updates && self.settings.looked_on != today() {
            look_for_updates(&self.news);
        }
    }

    fn sounding(&self) -> bool {
        self.license.is_some() && self.settings.on && !self.muted_for_now
    }

    fn play(&mut self, key: Option<Key>, motion: Motion, time: u64) {
        if self.sounding() {
            self.sound(key, motion, time);
        }
    }

    fn sound(&mut self, key: Option<Key>, motion: Motion, time: u64) {
        if self.gain == 0.0 {
            return;
        }
        if motion == Motion::Up && !self.settings.release_sounds {
            return;
        }
        if let Some(mut hit) = self.touch.hit(key, motion, time) {
            hit.volume *= self.gain;
            self.audio.play(hit, time);
        }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::IconDown => {
                let just_closed = self
                    .panel_closed
                    .is_some_and(|at| at.elapsed() < SAME_CLICK);
                self.open_at_click = self.panel.is_some() || just_closed;
            }
            News::IconUp(icon) => {
                if !self.open_at_click {
                    self.open_panel(Some(icon));
                } else {
                    self.panel = None;
                }
            }
            News::Mute => {
                let on = !self.sounding();
                self.set_on(on);
                self.changed_outside_the_panel();
            }
            News::MuteForAnHour => {
                self.muted_for_now = true;
                self.set_timer(HOUR_TIMER, HOUR_MS);
                self.show_icon();
                self.changed_outside_the_panel();
            }
            News::ReleaseSounds => {
                self.settings.release_sounds = !self.settings.release_sounds;
                self.tray.show_release_sounds(self.settings.release_sounds);
                self.save();
                self.start_preview(SAMPLE);
            }
            News::StartWithWindows => {
                let _ = startup::set(self.tray.starts_with_windows());
                // If Windows refused it, the check mark must not say otherwise.
                self.tray.show_start_with_windows(startup::is_on());
            }
            News::LookForUpdates => {
                self.settings.look_for_updates = self.tray.looks_for_updates();
                self.save();
                self.changed_outside_the_panel();
            }
            News::Newest(version) => {
                self.settings.newest = version;
                self.settings.looked_on = today();
                self.save();
                self.changed_outside_the_panel();
            }
            // SAFETY: only ends the message loop of this thread.
            News::Exit => unsafe { PostQuitMessage(0) },
            News::Loaded(id, profile) => self.change_switch(id, *profile),
            News::FromPanel(message) => self.obey(message),
            News::PanelClosed(number) => {
                if self.panel.as_ref().is_some_and(|(open, _)| *open == number) {
                    self.panel = None;
                    self.panel_closed = Some(Instant::now());
                }
            }
        }
    }

    fn obey(&mut self, message: ToEngine) {
        match message {
            ToEngine::SetOn(on) => {
                self.set_on(on);
                self.start_preview(SAMPLE);
            }
            ToEngine::SetVolume(volume) => {
                self.settings.volume = volume.min(100);
                self.gain = self.settings.gain();
                // Plays once, when the slider stops moving.
                if self.sounding() {
                    self.preview = SAMPLE;
                    self.set_timer(PREVIEW_TIMER, SLIDER_STOPPED_MS);
                }
            }
            ToEngine::Understood => self.settings.understood = true,
            ToEngine::Unlock(key) => self.unlock(key),
            ToEngine::TestSound => {
                self.preview = PREVIEW;
                self.next_preview_step();
            }
            // Comes back as `News::Loaded`.
            ToEngine::Pick(_) => {}
        }
        self.save();
    }

    fn unlock(&mut self, key: String) {
        // A wrong key never takes away a license.
        let license = klybbi_license::check(&key);
        let wrong_key = license.is_none();
        if !wrong_key {
            self.license = license;
            self.settings.license = key.trim().into();
            self.settings.on = true;
            self.show_icon();
        }
        if let Some((_, panel)) = &self.panel {
            panel.send(ToPanel::Changed(State {
                wrong_key,
                ..self.state()
            }));
        }
        if !wrong_key {
            self.start_preview(PREVIEW);
        }
    }

    fn set_on(&mut self, on: bool) {
        self.settings.on = on;
        self.muted_for_now = false;
        self.stop_timer(HOUR_TIMER);
        self.show_icon();
        self.save();
    }

    fn change_switch(&mut self, id: String, profile: Profile) {
        let switch = Arc::new(profile.switch);
        self.touch.change_switch(Arc::clone(&switch));
        self.audio.change_switch(switch);
        self.settings.switch = id;
        self.show_icon();
        self.save();
        self.start_preview(PREVIEW);
    }

    fn start_preview(&mut self, steps: &'static [Step]) {
        self.preview = if self.sounding() { steps } else { &[] };
        self.next_preview_step();
    }

    fn next_preview_step(&mut self) {
        if let Some(((name, motion), rest)) = self.preview.split_first() {
            self.preview = rest;
            // Without a license, the only preview is the test sound.
            if self.sounding() || self.license.is_none() {
                self.sound(Key::from_name(name), *motion, clock::now());
            }
            self.set_timer(PREVIEW_TIMER, PREVIEW_STEP_MS);
        } else {
            self.stop_timer(PREVIEW_TIMER);
        }
    }

    fn open_panel(&mut self, icon: Option<Place>) {
        if self.panel.is_some() {
            return;
        }
        self.panels_opened += 1;
        let first = ToPanel::Open {
            icon: icon.or_else(|| self.tray.place()),
            state: self.state(),
        };
        let panel = Panel::open(first, &self.news, self.panels_opened);
        self.panel = Some((self.panels_opened, panel));
    }

    fn state(&self) -> State {
        let newest = self.settings.newest.parse().ok();
        let newer = newest.filter(|newest| *newest > Version::this());
        State {
            licensed: self.license.is_some(),
            wrong_key: false,
            on: self.settings.on,
            muted_for_now: self.muted_for_now,
            volume: self.settings.volume,
            switch: self.settings.switch.clone(),
            switches: self.switches.clone(),
            first_time: !self.settings.understood,
            newer: newer.filter(|_| self.settings.look_for_updates),
        }
    }

    /// The panel already knows about its own changes.
    fn changed_outside_the_panel(&self) {
        if let Some((_, panel)) = &self.panel {
            panel.send(ToPanel::Changed(self.state()));
        }
    }

    fn show_icon(&mut self) {
        let chosen = self.switches.iter().find(|s| s.id == self.settings.switch);
        let name = chosen.map_or("", |switch| &switch.name);
        let owner = self.license.as_ref().map(|license| license.name.as_str());
        self.tray.show(self.sounding(), name, owner);
    }

    fn save(&self) {
        if let Some(saver) = &self.saver {
            saver.save(&self.settings);
        }
    }

    fn set_timer(&self, timer: usize, ms: u32) {
        // SAFETY: the window belongs to this thread. Starting a timer again restarts it.
        unsafe { SetTimer(Some(self.window), timer, ms, None) };
    }

    fn stop_timer(&self, timer: usize) {
        // SAFETY: the window belongs to this thread. Stopping a stopped timer does nothing.
        let _ = unsafe { KillTimer(Some(self.window), timer) };
    }
}

/// The number of days since 1970.
fn today() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    now.map_or(0, |time| time.as_secs() / DAY.as_secs())
}

impl Handler for App {
    fn key(&mut self, key: Option<Key>, motion: Motion, time: u64) {
        self.play(key, motion, time);
    }

    fn message(&mut self, message: u32, wparam: usize) {
        match (message, wparam) {
            (NEWS, _) => {
                while let Ok(news) = self.inbox.try_recv() {
                    self.hear(news);
                }
            }
            (OPEN_PANEL, _) => self.open_panel(None),
            (WM_TIMER, PREVIEW_TIMER) => self.next_preview_step(),
            (WM_TIMER, HOUR_TIMER) => {
                self.muted_for_now = false;
                self.stop_timer(HOUR_TIMER);
                self.show_icon();
                self.changed_outside_the_panel();
            }
            (WM_TIMER, UPDATE_TIMER) => {
                self.look_for_updates();
                self.set_timer(UPDATE_TIMER, HOUR_MS);
            }
            // Perhaps the taskbar became light or dark.
            (WM_SETTINGCHANGE, _) => self.show_icon(),
            // Perhaps an installer asks Klybbi to end.
            (WM_CLOSE, _) => self.hear(News::Exit),
            // Windows is closing. Dropping the saver waits until all is saved.
            (WM_ENDSESSION, closing) if closing != 0 => self.saver = None,
            _ => {}
        }
    }
}
