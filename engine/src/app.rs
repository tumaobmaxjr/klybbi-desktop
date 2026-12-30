//! Ties everything together on the main thread: keys, sound, settings, the icon and the
//! panel. Nothing here may wait, because the next key would wait too.

use crate::audio::Audio;
use crate::config::{Saver, Settings};
use crate::input::Handler;
use crate::link::{Panel, look_for_updates};
use crate::mail::{Mail, NEWS, OPEN_PANEL};
use crate::sounds::{Job, Sounds};
use crate::switches::{Switches, design};
use crate::tray::Tray;
use crate::{clock, setup, startup};
use anyhow::Result;
use klybbi_core::{Key, Motion, Profile, Switch, Touch};
use klybbi_link::{Place, State, SwitchInfo, ToEngine, ToPanel, Version, tidy};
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
    /// The job with this number picked or made a switch, and it is ready.
    Loaded(u32, SwitchInfo, Arc<Switch>),
    /// The user moved the sliders of a sound, and this is how it sounds now.
    Slid(SwitchInfo, Arc<Switch>),
    /// The job with this number deleted the switch with this id, or couldn't load it.
    Gone(u32, String),
    /// The job with this number couldn't load a switch, because another program uses its file.
    Busy(u32),
    /// What another thread read in the folder for the user's own sounds.
    Looked(Vec<SwitchInfo>),
    /// What is in that folder now.
    Yours(Vec<SwitchInfo>),
    /// The sound with this id has a new name.
    Renamed(String, String),
    /// A sound was saved. Its id is only another one if it had to go in another file.
    Saved {
        before: String,
        now: String,
    },
    /// It tries again.
    NotSaved(String),
    /// The job with this number is done, and the news about it came before this.
    Done(u32),
    /// From the panel with this number.
    FromPanel(u64, ToEngine),
    PanelClosed(u64),
}

pub struct App {
    window: HWND,
    news: Mail<News>,
    inbox: Receiver<News>,
    settings: Settings,
    saver: Option<Saver>,
    muted_for_now: bool,
    gain: f32,
    touch: Touch,
    audio: Audio,
    tray: Tray,
    sounds: Option<Sounds>,
    /// The numbers of the last job and of the last one that is done.
    jobs: u32,
    done: u32,
    switches: Switches,
    panel: Option<(u64, Panel)>,
    panels_opened: u64,
    /// How many messages came from the open panel.
    heard: u32,
    /// The panel must hear something, but not before all jobs are done.
    owes_news: bool,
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
        missing: Option<String>,
        measure: Option<rtrb::Producer<crate::audio::Report>>,
    ) -> Result<Self> {
        let switches = Switches::new(&settings.switch, &profile, missing)?;
        let switch = Arc::new(profile.switch);
        let sounds = Sounds::start(&news, switches.chosen_id())?;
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
            settings,
            saver: Some(saver),
            muted_for_now: false,
            touch: Touch::new(Arc::clone(&switch), clock::now()),
            audio: Audio::start(switch, measure)?,
            sounds: Some(sounds),
            jobs: 0,
            done: 0,
            switches,
            panel: None,
            panels_opened: 0,
            heard: 0,
            owes_news: false,
            panel_closed: None,
            open_at_click: false,
            preview: &[],
        };
        app.work(Job::Look);
        app.show_icon();
        if setup::is_installed() {
            app.set_timer(UPDATE_TIMER, FIRST_LOOK_MS);
        }
        Ok(app)
    }

    /// New users see where Klybbi lives. After an update (`updated`), people see that it
    /// worked.
    pub fn open_panel_if_needed(&mut self, updated: bool) {
        if updated || !self.settings.welcomed {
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
        self.settings.on && !self.muted_for_now
    }

    fn play(&mut self, key: Option<Key>, motion: Motion, time: u64) {
        if !self.sounding() || self.gain == 0.0 {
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
                self.tell_panel();
            }
            News::MuteForAnHour => self.obey(ToEngine::MuteForAnHour),
            News::ReleaseSounds => {
                self.obey(ToEngine::SetReleaseSounds(!self.settings.release_sounds));
            }
            News::StartWithWindows => {
                self.obey(ToEngine::SetStartWithWindows(
                    self.tray.starts_with_windows(),
                ));
            }
            News::LookForUpdates => {
                self.obey(ToEngine::SetLookForUpdates(!self.settings.look_for_updates));
            }
            News::Newest(version) => {
                self.settings.newest = version;
                self.settings.looked_on = today();
                self.save();
                self.tell_panel();
            }
            News::Exit => self.obey(ToEngine::Exit),
            News::Loaded(job, info, switch) => {
                self.change_switch(switch);
                if self.switches.loaded(job, info) {
                    self.tell_panel();
                }
                self.show_icon();
                self.save();
                self.play_preview();
            }
            News::Slid(info, switch) => {
                self.change_switch(switch);
                if self.switches.slid(info) {
                    self.play_soon();
                } else {
                    self.play_preview();
                }
            }
            News::Gone(job, id) => {
                self.switches.remove(&id);
                self.pick_instead(job);
            }
            News::Busy(job) => self.pick_instead(job),
            News::Looked(sounds) => {
                self.work(Job::Found(sounds));
            }
            News::Yours(yours) => {
                self.switches.found(yours);
                if let Some(id) = self.switches.back_again() {
                    self.pick(id);
                }
                self.tell_panel();
            }
            News::Renamed(id, name) => {
                self.switches.rename(&id, &name);
                self.show_icon();
            }
            News::Saved { before, now } => {
                if self.switches.saved(&before, &now) {
                    self.save();
                    self.tell_panel();
                }
                if before != now {
                    // The old file is still there, so there are two sounds now.
                    self.work(Job::Look);
                }
            }
            News::NotSaved(id) => {
                if self.switches.not_saved(&id) {
                    self.tell_panel();
                }
            }
            News::Done(job) => {
                self.done = job;
                if self.owes_news {
                    self.tell_panel();
                }
            }
            News::FromPanel(number, message) => {
                let is_open = self.panel.as_ref().is_some_and(|(open, _)| *open == number);
                if is_open && message != ToEngine::Again {
                    self.heard += 1;
                }
                self.obey(message);
            }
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
            ToEngine::Again => {
                self.tell_panel();
                return;
            }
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
            // Loading takes a few milliseconds, so the main thread doesn't do it.
            ToEngine::Pick(id) => self.pick(id),
            ToEngine::NewSound => {
                let job = self.work(Job::New(self.switches.first_design()));
                self.switches.make(job);
                self.tell_panel();
            }
            ToEngine::ChangeSound(id, sliders) => {
                if let Some(design) = design(sliders) {
                    self.work(Job::Change(id, design));
                }
            }
            ToEngine::RenameSound(id, name) => {
                if let Some(name) = tidy(&name) {
                    self.work(Job::Rename(id, name));
                }
            }
            ToEngine::DeleteSound(id) => {
                self.work(Job::Delete(id));
                // Perhaps it is still there.
                self.tell_panel();
            }
            ToEngine::MuteForAnHour => {
                self.muted_for_now = true;
                self.set_timer(HOUR_TIMER, HOUR_MS);
                self.show_icon();
                self.tell_panel();
            }
            ToEngine::SetReleaseSounds(on) => {
                self.settings.release_sounds = on;
                self.tray.show_release_sounds(on);
                self.tell_panel();
                self.start_preview(SAMPLE);
            }
            ToEngine::SetStartWithWindows(on) => {
                let _ = startup::set(on);
                // If Windows refused it, the menu and the panel must not say otherwise.
                self.tray.show_start_with_windows(startup::is_on());
                self.tell_panel();
            }
            ToEngine::SetLookForUpdates(on) => {
                self.settings.look_for_updates = on;
                self.tray.show_look_for_updates(on);
                self.tell_panel();
            }
            ToEngine::Exit => {
                self.finish();
                // SAFETY: only ends the message loop of this thread.
                unsafe { PostQuitMessage(0) };
            }
        }
        self.save();
    }

    fn set_on(&mut self, on: bool) {
        self.settings.on = on;
        self.muted_for_now = false;
        self.stop_timer(HOUR_TIMER);
        self.show_icon();
        self.save();
    }

    fn change_switch(&mut self, switch: Arc<Switch>) {
        self.touch.change_switch(Arc::clone(&switch));
        self.audio.change_switch(switch);
    }

    fn play_preview(&mut self) {
        // Without the panel, nobody picked it now.
        if self.panel.is_some() {
            self.start_preview(PREVIEW);
        }
    }

    /// Klybbi ends. Waits until everything is saved.
    fn finish(&mut self) {
        self.sounds = None;
        // The files of sounds with a new name got that name now.
        while let Ok(news) = self.inbox.try_recv() {
            if let News::Saved { before, now } = news {
                self.switches.saved(&before, &now);
            }
        }
        self.save();
        self.saver = None;
    }

    fn pick(&mut self, id: String) {
        let job = self.work(Job::Pick(id.clone()));
        self.switches.pick(&id, job);
    }

    /// The job with this number has no switch.
    fn pick_instead(&mut self, job: u32) {
        if let Some(back) = self.switches.instead_of(job) {
            self.pick(back);
        }
        self.tell_panel();
    }

    /// Returns the number of the job, which is also in the news about it.
    fn work(&mut self, job: Job) -> u32 {
        self.jobs += 1;
        if let Some(sounds) = &self.sounds {
            sounds.send(self.jobs, job);
        }
        self.jobs
    }

    /// While a slider moves, one press plays now and then. The last one plays with the sound
    /// where the slider stopped.
    fn play_soon(&mut self) {
        if self.sounding() && self.preview.len() < SAMPLE.len() {
            self.preview = SAMPLE;
            self.set_timer(PREVIEW_TIMER, SLIDER_STOPPED_MS);
        }
    }

    fn start_preview(&mut self, steps: &'static [Step]) {
        self.preview = if self.sounding() { steps } else { &[] };
        self.next_preview_step();
    }

    fn next_preview_step(&mut self) {
        if let Some(((name, motion), rest)) = self.preview.split_first() {
            self.preview = rest;
            self.play(Key::from_name(name), *motion, clock::now());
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
        self.heard = 0;
        let first = ToPanel::Open {
            icon: icon.or_else(|| self.tray.place()),
            state: self.state(),
        };
        let panel = Panel::open(first, &self.news, self.panels_opened);
        self.panel = Some((self.panels_opened, panel));
        self.work(Job::Look);
        // Perhaps the last job wasn't done yet.
        self.tell_panel();
    }

    fn state(&self) -> State {
        let newest = self.settings.newest.parse().ok();
        let newer = newest.filter(|newest| *newest > Version::this());
        State {
            on: self.settings.on,
            muted_for_now: self.muted_for_now,
            volume: self.settings.volume,
            switch: self.switches.chosen_id().into(),
            switches: self.switches.all().to_vec(),
            first_time: !self.settings.understood,
            newer: newer.filter(|_| self.settings.look_for_updates),
            release_sounds: self.settings.release_sounds,
            start_with_windows: startup::is_on(),
            look_for_updates: self.settings.look_for_updates,
            unsaved: self.switches.is_unsaved(),
            heard: self.heard,
        }
    }

    /// Not needed after a change that the panel already shows by itself.
    ///
    /// If a job isn't done, the panel hears it after that. Then the list has everything that
    /// the user did, and nothing on the panel jumps back.
    fn tell_panel(&mut self) {
        self.owes_news = self.done < self.jobs;
        if let Some((_, panel)) = &self.panel
            && !self.owes_news
        {
            panel.send(ToPanel::Changed(self.state()));
        }
    }

    fn show_icon(&mut self) {
        let sounding = self.sounding();
        let name = self.switches.chosen().map_or("", |switch| &switch.name);
        self.tray.show(sounding, name);
    }

    fn save(&mut self) {
        self.settings.switch = self.switches.last_choice().into();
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
                self.tell_panel();
            }
            (WM_TIMER, UPDATE_TIMER) => {
                self.look_for_updates();
                self.set_timer(UPDATE_TIMER, HOUR_MS);
            }
            // Perhaps the taskbar became light or dark.
            (WM_SETTINGCHANGE, _) => self.show_icon(),
            // Perhaps an installer asks Klybbi to end.
            (WM_CLOSE, _) => self.hear(News::Exit),
            // Windows is closing.
            (WM_ENDSESSION, closing) if closing != 0 => self.finish(),
            _ => {}
        }
    }
}
