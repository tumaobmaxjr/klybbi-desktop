//! Loads the switches, and keeps the sounds that people make: one sound pack for each of
//! them in `Documents\Klybbi Sounds`. That folder stays when Klybbi is uninstalled.
//!
//! All of it happens on other threads. Making a sound or reading a slow folder takes longer
//! than the next key may wait.
//!
//! The path of a file is the id of its sound, so it stays the same while Klybbi runs. A sound
//! with a new name has its file renamed when Klybbi ends.

use crate::app::News;
use crate::mail::Mail;
use crate::switches;
use anyhow::{Context, Result};
use klybbi_core::{Design, Profile, Switch};
use klybbi_link::SwitchInfo;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
    FOLDERID_Documents, KF_FLAG_DONT_VERIFY, SHFILEOPSTRUCTW, SHFileOperationW,
    SHGetKnownFolderPath,
};
use windows::core::PCWSTR;

/// Moving a slider changes the sound many times, so it is saved when it stands still.
const SETTLE: Duration = Duration::from_millis(500);

/// The longest time between two tries, when saving doesn't work.
const LONGEST_PAUSE: Duration = Duration::from_secs(60);

/// How often it tries to open a file, or to save the last changes when Klybbi ends, and the
/// time between two tries. Another program, such as OneDrive, may use the file for a moment.
const TRIES: u32 = 5;
const SHORT_PAUSE: Duration = Duration::from_millis(100);

/// How long Klybbi waits for the last sound to be saved when it ends.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// People can give their sounds to others, so nothing in them says who made them.
const AUTHOR: &str = "Designed in Klybbi";

const FIRST_NAME: &str = "My sound";

/// More sounds than this in the folder are not shown.
const MOST: usize = 500;

pub enum Job {
    /// Choose a switch by its id.
    Pick(String),
    /// Make a new sound that starts with this design, and choose it.
    New(Design),
    /// New sliders for the sound with this id. Like the next two, it does nothing if another
    /// one is chosen by now.
    Change(String, Design),
    /// A new name for the sound with this id.
    Rename(String, String),
    /// Put the sound with this id in the Recycle Bin.
    Delete(String),
    /// Look which sounds are in the folder.
    Look,
    /// These were in the folder, but some may have changed while it was read.
    Found(Vec<SwitchInfo>),
}

/// Dropping it waits until the last change is saved.
pub struct Sounds {
    jobs: Option<Sender<(u32, Job)>>,
    ended: Receiver<()>,
}

impl Sounds {
    /// `chosen` is the id of the switch that sounds at first.
    pub fn start(news: &Mail<News>, chosen: &str) -> Result<Self> {
        let (jobs, waiting) = channel();
        let (working, ended) = channel();
        let (mail, chosen) = (news.clone(), chosen.to_owned());
        std::thread::Builder::new()
            .name("klybbi-sounds".into())
            .spawn(move || {
                // `ended` hears it when the thread ends, because this goes away with it.
                let _working: Sender<()> = working;
                // SAFETY: called once, at the start of a thread that nothing else has set up.
                // The Recycle Bin needs it.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                let mut workshop = Workshop::new(folder(), mail);
                workshop.used.insert(chosen);
                workshop.run(&waiting);
            })
            .context("couldn't start the thread for sounds")?;
        Ok(Self {
            jobs: Some(jobs),
            ended,
        })
    }

    /// Never waits. Each job has a higher number than the one before.
    pub fn send(&self, number: u32, job: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send((number, job));
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        self.jobs = None;
        let _ = self.ended.recv_timeout(LONGEST_WAIT);
    }
}

/// Also right if someone moved their documents to another place, such as OneDrive.
fn folder() -> PathBuf {
    // SAFETY: on success, `path` is a text that ends with a zero. It is freed once, after it
    // was copied.
    let documents = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DONT_VERIFY, None).map(|path| {
            let copy = OsString::from_wide(path.as_wide());
            CoTaskMemFree(Some(path.as_ptr().cast()));
            PathBuf::from(copy)
        })
    };
    let documents = documents.ok();
    let documents = documents.or_else(|| Some(std::env::home_dir()?.join("Documents")));
    documents.unwrap_or_default().join("Klybbi Sounds")
}

/// All sounds in the folder that can be played.
fn list(folder: &Path) -> Vec<SwitchInfo> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let sounds = files.filter_map(|file| {
        let path = file.path();
        let is_zip = path.extension()?.eq_ignore_ascii_case("zip");
        let id = path.to_str().filter(|_| is_zip)?;
        Some(switches::info(id, &load(id).ok()?))
    });
    sounds.take(MOST).collect()
}

/// Waits a little if another program uses the file.
fn load(id: &str) -> Result<Profile> {
    for _ in 1..TRIES {
        let result = switches::load(id);
        if !result.as_ref().is_err_and(is_busy) {
            return result;
        }
        std::thread::sleep(SHORT_PAUSE);
    }
    switches::load(id)
}

fn is_busy(error: &anyhow::Error) -> bool {
    let code = error.downcast_ref().and_then(io::Error::raw_os_error);
    let busy = [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION];
    busy.iter().any(|busy| code == Some(busy.0 as i32))
}

/// A sound that the user made.
struct Mine {
    file: PathBuf,
    /// The ids it had before it had to go in another file. The panel may not know the new one
    /// yet.
    old_ids: Vec<String>,
    name: String,
    author: String,
    design: Design,
    /// Not saved yet.
    changed: bool,
}

impl Mine {
    fn id(&self) -> String {
        self.file.to_string_lossy().into()
    }

    fn is(&self, id: &str) -> bool {
        self.id() == id || self.old_ids.iter().any(|old| old == id)
    }

    fn is_like(&self, sound: &SwitchInfo) -> bool {
        sound.name == self.name && sound.design == Some(self.design.values())
    }

    fn pack(&self) -> Vec<u8> {
        self.design.to_zip(&self.name, &self.author)
    }

    /// What the panel shows, and how it sounds.
    fn load(&self) -> Option<(SwitchInfo, Arc<Switch>)> {
        let profile = Profile::from_zip(&self.pack()).ok()?;
        let info = switches::info(&self.id(), &profile);
        Some((info, Arc::new(profile.switch)))
    }

    /// Writes the file, or another one if that would lose something.
    fn save(&mut self, folder: &Path, used: &BTreeSet<String>) -> Result<()> {
        let file = if can_be_replaced(&self.file)? {
            self.file.clone()
        } else {
            free(folder, &self.name, used)
        };
        write(&file, &self.pack())?;
        self.file = file;
        Ok(())
    }
}

struct Workshop {
    folder: PathBuf,
    news: Mail<News>,
    /// The number of the job that it does now.
    job: u32,
    /// The sound that the sliders change, or `None` if the chosen switch has no sliders.
    mine: Option<Mine>,
    /// Sounds that couldn't be saved before the user chose another one. It tries again until
    /// Klybbi ends.
    unsaved: Vec<Mine>,
    /// The ids of what was saved or deleted while another thread reads the folder, or `None`
    /// if nothing reads it.
    touched: Option<BTreeSet<String>>,
    /// The ids of all sounds since Klybbi started. No other sound gets them: the panel may
    /// still show one that is gone, and what the user does with it would change the other one.
    used: BTreeSet<String>,
    /// The files that get another name when Klybbi ends, with the names of their sounds.
    renamed: BTreeMap<PathBuf, String>,
    /// How long it waits for another change before it saves.
    pause: Duration,
    /// Tests must not fill the Recycle Bin.
    recycle: fn(&Path) -> bool,
}

impl Workshop {
    fn new(folder: PathBuf, news: Mail<News>) -> Self {
        Self {
            folder,
            news,
            job: 0,
            mine: None,
            unsaved: Vec::new(),
            touched: None,
            used: BTreeSet::new(),
            renamed: BTreeMap::new(),
            pause: SETTLE,
            recycle,
        }
    }

    fn run(mut self, jobs: &Receiver<(u32, Job)>) {
        while let Some(mut job) = self.next(jobs) {
            while let Ok(newer) = jobs.try_recv() {
                // Only the last place of a slider matters.
                let is_old =
                    matches!((&job.1, &newer.1), (Job::Change(a, _), Job::Change(b, _)) if a == b);
                if !is_old {
                    self.work(job);
                }
                job = newer;
            }
            self.work(job);
        }
        self.end();
    }

    /// Waits for the next job, and saves when there is none for a while. `None` means that
    /// Klybbi ends.
    fn next(&mut self, jobs: &Receiver<(u32, Job)>) -> Option<(u32, Job)> {
        self.pause = SETTLE;
        while !self.is_saved() {
            match jobs.recv_timeout(self.pause) {
                Err(RecvTimeoutError::Timeout) => self.save_or_wait_longer(),
                job => return job.ok(),
            }
        }
        jobs.recv().ok()
    }

    fn work(&mut self, (number, job): (u32, Job)) {
        self.job = number;
        self.start(job);
        self.news.send(News::Done(number));
    }

    fn start(&mut self, job: Job) {
        match job {
            Job::Pick(id) => {
                self.leave();
                self.pick(&id);
            }
            Job::New(design) => {
                self.leave();
                self.start_new(design);
            }
            Job::Change(id, design) => {
                if let Some(mine) = self.mine(&id) {
                    mine.design = design;
                    mine.changed = true;
                    if let Some((info, switch)) = mine.load() {
                        self.news.send(News::Slid(info, switch));
                    }
                }
            }
            Job::Rename(id, name) => {
                if let Some(mine) = self.mine(&id).filter(|mine| mine.name != name) {
                    mine.changed = true;
                    mine.name.clone_from(&name);
                    let id = mine.id();
                    self.news.send(News::Renamed(id, name));
                }
            }
            Job::Delete(id) => {
                if self.mine(&id).is_some() {
                    self.save_mine();
                    self.delete();
                }
            }
            Job::Look => {
                if self.touched.is_none() {
                    self.touched = Some(BTreeSet::new());
                    self.look();
                }
            }
            Job::Found(sounds) => self.found(sounds),
        }
    }

    /// Another thread reads the folder, so people can still choose another switch while that
    /// is slow.
    fn look(&self) {
        let (folder, news) = (self.folder.clone(), self.news.clone());
        std::thread::spawn(move || news.send(News::Looked(list(&folder))));
    }

    fn found(&mut self, mut sounds: Vec<SwitchInfo>) {
        // What was saved in the meantime may have been read before that.
        for id in self.touched.take().unwrap_or_default() {
            sounds.retain(|sound| sound.id != id);
            sounds.extend(load(&id).map(|pack| switches::info(&id, &pack)));
        }
        let changed = self.mine.iter().filter(|mine| mine.changed);
        for mine in changed.chain(&self.unsaved) {
            sounds.retain(|sound| sound.id != mine.id());
            sounds.extend(mine.load().map(|(info, _)| info));
        }
        // Another program may have changed the sound that the sliders are for.
        let mut found = sounds.iter();
        if let Some(mine) = &self.mine
            && found.any(|sound| sound.id == mine.id() && !mine.is_like(sound))
        {
            self.pick(&mine.id());
        }
        self.used
            .extend(sounds.iter().map(|sound| sound.id.clone()));
        self.news.send(News::Yours(sounds));
    }

    /// Something happened to the file of the sound with this id.
    fn touch(&mut self, id: String) {
        if let Some(touched) = &mut self.touched {
            touched.insert(id);
        }
    }

    fn mine(&mut self, id: &str) -> Option<&mut Mine> {
        self.mine.as_mut().filter(|mine| mine.is(id))
    }

    fn pick(&mut self, id: &str) {
        if let Some(unsaved) = self.unsaved.iter().position(|mine| mine.id() == id) {
            self.mine = Some(self.unsaved.remove(unsaved));
            self.play_mine();
            return;
        }
        let profile = match load(id) {
            Ok(profile) => profile,
            Err(error) => {
                self.news.send(if is_busy(&error) {
                    News::Busy(self.job)
                } else {
                    News::Gone(self.job, id.into())
                });
                return;
            }
        };
        self.mine = profile.design.map(|design| Mine {
            file: id.into(),
            old_ids: Vec::new(),
            name: profile.name.clone(),
            author: profile.author.clone(),
            design,
            changed: false,
        });
        let info = switches::info(id, &profile);
        let switch = Arc::new(profile.switch);
        self.news.send(News::Loaded(self.job, info, switch));
    }

    fn start_new(&mut self, design: Design) {
        let file = free(&self.folder, FIRST_NAME, &self.used);
        let name = file.file_stem().map(|name| name.to_string_lossy().into());
        let mine = Mine {
            file,
            old_ids: Vec::new(),
            name: name.unwrap_or_else(|| FIRST_NAME.into()),
            author: AUTHOR.into(),
            design,
            changed: true,
        };
        self.used.insert(mine.id());
        self.mine = Some(mine);
        self.play_mine();
        self.save_mine();
    }

    fn play_mine(&self) {
        if let Some((info, switch)) = self.mine.as_ref().and_then(Mine::load) {
            self.news.send(News::Loaded(self.job, info, switch));
        }
    }

    fn is_saved(&self) -> bool {
        self.unsaved.is_empty() && !self.mine.as_ref().is_some_and(|mine| mine.changed)
    }

    /// Saves all changes, as far as that works now.
    fn save(&mut self) {
        self.save_mine();
        for mine in std::mem::take(&mut self.unsaved) {
            let mine = self.try_to_save(mine);
            self.unsaved.extend(Some(mine).filter(|mine| mine.changed));
        }
    }

    fn save_mine(&mut self) {
        if let Some(mine) = self.mine.take_if(|mine| mine.changed) {
            self.mine = Some(self.try_to_save(mine));
        }
    }

    fn save_or_wait_longer(&mut self) {
        self.save();
        // Mostly it works a moment later, so only the second problem is worth a word.
        if self.pause > SETTLE
            && let Some(mine) = self.mine.as_ref().filter(|mine| mine.changed)
        {
            self.news.send(News::NotSaved(mine.id()));
        }
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
    }

    fn try_to_save(&mut self, mut mine: Mine) -> Mine {
        let before = mine.id();
        if mine.save(&self.folder, &self.used).is_err() {
            return mine;
        }
        mine.changed = false;
        let now = mine.id();
        if now != before {
            mine.old_ids.push(before.clone());
        }
        self.renamed.remove(Path::new(&before));
        if !fits(&mine.file, &mine.name) {
            self.renamed.insert(mine.file.clone(), mine.name.clone());
        }
        self.used.insert(now.clone());
        self.touch(now.clone());
        self.news.send(News::Saved { before, now });
        mine
    }

    /// The user goes on to something else.
    fn leave(&mut self) {
        self.save_mine();
        self.unsaved
            .extend(self.mine.take().filter(|mine| mine.changed));
    }

    fn delete(&mut self) {
        let is_gone = |mine: &mut Mine| !mine.file.exists() || (self.recycle)(&mine.file);
        if let Some(mine) = self.mine.take_if(is_gone) {
            self.renamed.remove(&mine.file);
            self.touch(mine.id());
            self.news.send(News::Gone(self.job, mine.id()));
        }
    }

    fn end(&mut self) {
        for _ in 1..TRIES {
            self.save();
            if self.is_saved() {
                break;
            }
            std::thread::sleep(SHORT_PAUSE);
        }
        self.save();
        self.rename_files();
    }

    /// Nobody needs the old ids any more.
    fn rename_files(&mut self) {
        for (file, name) in std::mem::take(&mut self.renamed) {
            let folder = file.parent().unwrap_or(&self.folder);
            let new = free(folder, &name, &BTreeSet::new());
            // If another program uses the file, it keeps its old name.
            if fs::rename(&file, &new).is_ok() {
                let [before, now] = [&file, &new].map(|file| file.to_string_lossy().into());
                self.news.send(News::Saved { before, now });
            }
        }
    }
}

/// `false` if replacing this file would lose something. Someone may have put a recording in
/// it, for example.
fn can_be_replaced(file: &Path) -> Result<bool> {
    match fs::read(file) {
        Ok(pack) => Ok(Profile::from_zip(&pack).is_ok_and(|pack| pack.is_only_its_design())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

/// A power cut while it writes leaves the old file.
fn write(file: &Path, pack: &[u8]) -> Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("zip.new");
    let written = File::create(&new).and_then(|mut out| {
        out.write_all(pack)?;
        out.sync_all()
    });
    let written = written.and_then(|()| fs::rename(&new, file));
    if written.is_err() {
        // For example, the disk is full.
        let _ = fs::remove_file(&new);
    }
    Ok(written?)
}

/// The name as a file name. Windows doesn't allow all signs, and keeps a few names for itself.
fn file_name(name: &str) -> String {
    let name = name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "");
    let name = name.trim_matches([' ', '.']);
    let first = name.split('.').next().unwrap_or_default().trim();
    let first = first.to_ascii_uppercase();
    let port = |port| {
        let number = first.strip_prefix(port);
        number.is_some_and(|number: &str| number.chars().count() == 1)
    };
    let taken = ["", "CON", "PRN", "AUX", "NUL"].contains(&first.as_str());
    if taken || port("COM") || port("LPT") {
        format!("Sound {name}").trim().into()
    } else {
        name.into()
    }
}

/// A file with this name that isn't there yet: "Name.zip", "Name 2.zip" and so on. It has none
/// of the ids in `used`.
fn free(folder: &Path, name: &str, used: &BTreeSet<String>) -> PathBuf {
    let name = file_name(name);
    let mut file = folder.join(format!("{name}.zip"));
    let mut number = 2;
    while file.exists() || used.contains(&*file.to_string_lossy()) {
        file.set_file_name(format!("{name} {number}.zip"));
        number += 1;
    }
    file
}

/// If the file already has this name, perhaps with a number after it.
fn fits(file: &Path, name: &str) -> bool {
    let is = file.file_stem().unwrap_or_default().to_string_lossy();
    let (is, name) = (is.to_lowercase(), file_name(name).to_lowercase());
    is.strip_prefix(&name).is_some_and(|rest| {
        let number = rest.strip_prefix(' ').unwrap_or("x");
        rest.is_empty() || number.chars().all(|c| c.is_ascii_digit())
    })
}

/// Puts a file in the Recycle Bin, where it can be brought back.
fn recycle(file: &Path) -> bool {
    // It is a list of files, so an extra zero ends it.
    let files: Vec<u16> = file.as_os_str().encode_wide().chain([0, 0]).collect();
    // Windows only asks if there is no Recycle Bin, because then the file would be gone.
    let how = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI;
    let mut delete = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(files.as_ptr()),
        fFlags: how.0 as u16,
        ..Default::default()
    };
    // SAFETY: `delete` and the list in it are valid until the function returns.
    let problem = unsafe { SHFileOperationW(&raw mut delete) };
    problem == 0 && !delete.fAnyOperationsAborted.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;
    use klybbi_core::{Category, DESIGN_VERSION, STARTING_POINTS};
    use klybbi_link::Group;
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Foundation::HWND;

    /// A workshop with an empty folder that is removed at the end of the test.
    struct Test {
        workshop: Workshop,
        news: Receiver<News>,
        jobs: u32,
    }

    impl Test {
        fn new(name: &str) -> Self {
            let folder = format!("klybbi-sounds-{}-{name}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            let _ = fs::remove_dir_all(&folder);
            // Without a window, the messages wait on this thread and nobody reads them.
            let (mail, news) = Mail::new(HWND::default());
            let mut workshop = Workshop::new(folder, mail);
            workshop.recycle = |file| fs::remove_file(file).is_ok();
            Self {
                workshop,
                news,
                jobs: 0,
            }
        }

        /// Returns the news, without the last one that says that the job is done.
        fn work(&mut self, job: Job) -> Vec<News> {
            self.jobs += 1;
            self.workshop.work((self.jobs, job));
            let mut news: Vec<_> = self.news.try_iter().collect();
            assert!(matches!(news.pop(), Some(News::Done(job)) if job == self.jobs));
            news
        }

        /// Makes a sound with this name, and returns its id.
        fn make(&mut self, name: &str) -> String {
            self.work(new(Category::Creamy));
            self.rename(name);
            self.save();
            self.id()
        }

        fn save(&mut self) -> Vec<News> {
            self.workshop.save();
            self.news.try_iter().collect()
        }

        /// The id of the sound that the sliders change.
        fn id(&self) -> String {
            self.workshop.mine.as_ref().unwrap().id()
        }

        fn change(&mut self, values: [u32; 6]) -> Vec<News> {
            self.work(Job::Change(self.id(), design(values)))
        }

        fn rename(&mut self, name: &str) -> Vec<News> {
            self.work(Job::Rename(self.id(), name.into()))
        }

        /// By name, because not every disk gives them in the same order.
        fn files(&self) -> Vec<String> {
            let files = fs::read_dir(&self.workshop.folder).into_iter().flatten();
            let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
            sorted(names)
        }

        fn names(&self) -> Vec<String> {
            let sounds = list(&self.workshop.folder).into_iter();
            sorted(sounds.map(|sound| sound.name))
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.workshop.folder);
        }
    }

    fn sorted(names: impl Iterator<Item = String>) -> Vec<String> {
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }

    fn start(category: Category) -> Design {
        let mut starts = STARTING_POINTS.into_iter();
        starts.find(|(known, _)| *known == category).unwrap().1
    }

    fn new(category: Category) -> Job {
        Job::New(start(category))
    }

    fn design(values: [u32; 6]) -> Design {
        Design::new(DESIGN_VERSION, values).unwrap()
    }

    fn loaded(news: &[News]) -> &SwitchInfo {
        let mut loaded = news.iter().filter_map(|news| match news {
            News::Loaded(_, info, _) | News::Slid(info, _) => Some(info),
            _ => None,
        });
        loaded.next().unwrap()
    }

    #[test]
    fn a_new_sound_is_chosen_and_saved_at_once() {
        let mut test = Test::new("new");
        let news = test.work(new(Category::Thocky));
        let info = loaded(&news);
        assert_eq!(
            (info.name.as_str(), info.group),
            ("My sound", Group::Thocky)
        );
        assert_eq!(info.design, Some(start(Category::Thocky).values()));
        assert!(info.yours);
        assert!(matches!(&news[1], News::Saved { now, .. } if *now == info.id));
        assert_eq!(test.files(), ["My sound.zip"]);

        let second = test.work(new(Category::Quiet));
        assert_eq!(loaded(&second).name, "My sound 2");
        assert_eq!(test.names(), ["My sound", "My sound 2"]);
        assert!(matches!(second[0], News::Loaded(2, ..)));
    }

    /// The panel may still show the old one, and a click on it would open the new one.
    #[test]
    fn a_new_sound_never_gets_the_id_of_one_that_is_gone() {
        let mut test = Test::new("ids");
        let folder = test.workshop.folder.clone();
        let first = test.make("Rain");
        fs::copy(&first, folder.join("My sound 2.zip")).unwrap();
        test.work(Job::Found(list(&folder)));
        test.work(Job::Delete(first));
        fs::remove_file(folder.join("My sound 2.zip")).unwrap();
        assert!(test.files().is_empty());
        test.work(new(Category::Quiet));
        assert_eq!(test.files(), ["My sound 3.zip"]);
    }

    #[test]
    fn a_changed_sound_comes_back_after_a_restart() {
        let mut test = Test::new("change");
        test.work(new(Category::Creamy));
        let news = test.change([10, 20, 30, 40, 50, 60]);
        assert_eq!(news.len(), 1, "it is saved later");
        assert!(!test.workshop.is_saved());
        let id = loaded(&news).id.clone();
        assert_eq!(test.save().len(), 1);
        assert!(test.save().is_empty(), "nothing changed since then");
        assert!(test.workshop.is_saved());

        let news = test.work(Job::Pick(id));
        assert_eq!(loaded(&news).design, Some([10, 20, 30, 40, 50, 60]));
        assert_eq!(test.files(), ["My sound.zip"]);
    }

    #[test]
    fn a_new_name_is_saved_and_the_file_gets_it_at_the_end() {
        let mut test = Test::new("rename");
        test.work(new(Category::Creamy));
        let id = test.id();
        let news = test.rename("Soft: rain?");
        assert!(matches!(news.as_slice(), [News::Renamed(_, name)] if name == "Soft: rain?"));
        assert!(test.rename("Soft: rain?").is_empty(), "nothing is new");
        let news = test.save();
        let [News::Saved { before, now }] = news.as_slice() else {
            panic!("not saved");
        };
        assert!(*before == id && *now == id, "the panel only knows this id");
        assert_eq!(test.names(), ["Soft: rain?"]);

        // The user leaves it and comes back at once.
        test.rename("Rain");
        let news = test.work(Job::Pick(id.clone()));
        assert_eq!(loaded(&news).name, "Rain");
        assert_eq!(loaded(&news).id, id);

        // Two sounds may have the same name, but not the same file.
        test.make("rain");
        test.make("Not for long");
        test.rename("My sound");
        let deleted = test.make("Deleted");
        test.work(Job::Delete(deleted));
        let files = ["My sound 2.zip", "My sound 3.zip", "My sound.zip"];
        assert_eq!(test.files(), files);
        test.workshop.end();
        let is_rain = |news: &News| match news {
            News::Saved { before, now } => {
                before.ends_with("My sound.zip") && now.ends_with("Rain 2.zip")
            }
            _ => panic!("nothing was renamed"),
        };
        let news: Vec<_> = test.news.try_iter().collect();
        assert_eq!(news.len(), 2);
        assert!(news.iter().any(is_rain));
        assert_eq!(test.files(), ["My sound 3.zip", "Rain 2.zip", "rain.zip"]);
        assert_eq!(test.names(), ["My sound", "Rain", "rain"]);
    }

    #[test]
    fn everything_is_saved_before_another_switch_is_chosen_and_at_the_end() {
        let mut test = Test::new("leave");
        test.work(new(Category::Creamy));
        test.rename("First");
        let first = test.id();
        let news = test.work(Job::Pick("custard".into()));
        assert!(matches!(news[0], News::Saved { .. }));
        assert!(!loaded(&news).yours);
        assert_eq!(test.names(), ["First"]);
        // Custard has no sliders, and the first sound isn't chosen any more.
        for id in ["custard".into(), first] {
            let change = Job::Change(id.clone(), design([1; 6]));
            assert!(test.work(change).is_empty());
            assert!(test.work(Job::Delete(id)).is_empty());
        }

        let (jobs, waiting) = channel();
        let folder = test.workshop.folder.clone();
        let id = || folder.join("My sound 2.zip").to_str().unwrap().to_owned();
        jobs.send((1, new(Category::Clicky))).unwrap();
        for value in 0..50 {
            let change = Job::Change(id(), design([value; 6]));
            jobs.send((2 + value, change)).unwrap();
        }
        let rename = Job::Rename(id(), "Last".into());
        jobs.send((60, rename)).unwrap();
        drop(jobs);
        let (mail, news) = Mail::new(HWND::default());
        Workshop::new(folder.clone(), mail).run(&waiting);
        let made = news.try_iter().filter_map(|news| match news {
            News::Loaded(_, info, _) | News::Slid(info, _) => info.design,
            _ => None,
        });
        let first = start(Category::Clicky).values();
        assert!(made.eq([first, [49; 6]]), "it skips to the newest sliders");
        assert_eq!(test.names(), ["First", "Last"]);
        assert_eq!(test.files(), ["Last.zip", "My sound.zip"]);
        let mut sounds = list(&folder).into_iter();
        let last = sounds.find(|sound| sound.name == "Last").unwrap();
        assert_eq!(last.design, Some([49; 6]));
    }

    /// Files on OneDrive may have to come from the internet, so this can take long.
    #[test]
    fn what_changes_while_the_folder_is_read_stays_changed() {
        let mut test = Test::new("slow");
        let [rain, sun, snow] = ["Rain", "Sun", "Snow"].map(|name| test.make(name));
        test.work(Job::Look);
        let wait = Duration::from_secs(20);
        let Ok(News::Looked(before)) = test.news.recv_timeout(wait) else {
            panic!("nobody looked");
        };
        assert_eq!(before.len(), 3);

        test.work(Job::Look);
        assert!(test.workshop.touched.is_some(), "one look at a time");
        test.work(Job::Pick(rain.clone()));
        test.change([7; 6]);
        test.work(Job::Pick(sun.clone()));
        test.work(Job::Delete(sun));
        let wind = test.make("Wind");
        // These changes aren't saved yet.
        test.rename("Storm");
        test.change([8; 6]);

        let news = test.work(Job::Found(before));
        let creamy = start(Category::Creamy).values();
        let expected = [
            (rain.as_str(), "Rain", [7; 6]),
            (&snow, "Snow", creamy),
            (&wind, "Storm", [8; 6]),
        ];
        assert_eq!(yours(&news), expected);
        assert!(test.workshop.touched.is_none());
    }

    /// For example, OneDrive brings a change from another PC.
    #[test]
    fn a_sound_that_another_program_changes_is_loaded_again() {
        let mut test = Test::new("synced");
        let id = test.make("Rain");
        let folder = test.workshop.folder.clone();
        let change = |sliders| fs::write(&id, design(sliders).to_zip("Sun", AUTHOR)).unwrap();
        let news = test.work(Job::Found(list(&folder)));
        assert!(
            matches!(news.as_slice(), [News::Yours(_)]),
            "nothing is new"
        );

        change([7; 6]);
        let news = test.work(Job::Found(list(&folder)));
        let [News::Loaded(_, info, _), News::Yours(_)] = news.as_slice() else {
            panic!("it must be loaded");
        };
        assert_eq!((info.name.as_str(), info.design), ("Sun", Some([7; 6])));
        test.rename("Storm");
        test.save();
        let look = || [News::Yours(list(&folder))];
        assert_eq!(yours(&look()), [(id.as_str(), "Storm", [7; 6])]);

        // The user changes it at the same time, and that wins.
        test.change([8; 6]);
        change([9; 6]);
        let news = test.work(Job::Found(list(&folder)));
        assert_eq!(yours(&news), [(id.as_str(), "Storm", [8; 6])]);
        test.save();
        assert_eq!(yours(&look()), [(id.as_str(), "Storm", [8; 6])]);
    }

    /// The id, the name and the sliders of what is in the list, by name.
    fn yours(news: &[News]) -> Vec<(&str, &str, [u8; 6])> {
        let [News::Yours(yours)] = news else {
            panic!("the app must hear it");
        };
        let yours = yours.iter();
        let mut yours: Vec<_> = yours
            .map(|sound| (&*sound.id, &*sound.name, sound.design.unwrap()))
            .collect();
        yours.sort_by_key(|(_, name, _)| *name);
        yours
    }

    /// For example, Windows can forbid programs to write in the documents.
    #[test]
    fn a_sound_that_can_not_be_saved_stays_until_klybbi_ends() {
        let mut test = Test::new("forbidden");
        let folder = test.workshop.folder.clone();
        fs::write(&folder, "").unwrap();
        test.work(new(Category::Creamy));
        test.rename("Rain");
        let rain = test.id();
        test.work(new(Category::Quiet));
        let second = test.id();
        assert_ne!(rain, second);
        let news = test.work(Job::Pick("custard".into()));
        assert!(!loaded(&news).yours);

        // Both are still in the list, and can be picked, heard and changed.
        let news = test.work(Job::Found(Vec::new()));
        let names: Vec<_> = yours(&news).iter().map(|(_, name, _)| *name).collect();
        assert_eq!(names, ["My sound 2", "Rain"]);
        let news = test.work(Job::Pick(rain.clone()));
        assert_eq!(loaded(&news).name, "Rain");
        test.change([9; 6]);
        test.work(Job::Pick(second));
        assert!(test.save().is_empty());

        fs::remove_file(&folder).unwrap();
        test.work(Job::Pick("custard".into()));
        assert_eq!(test.names(), ["My sound 2"], "the one that was chosen");
        test.workshop.end();
        assert!(test.workshop.is_saved());
        assert_eq!(test.names(), ["My sound 2", "Rain"]);
        assert_eq!(test.files(), ["My sound 2.zip", "Rain.zip"]);
        let news = test.work(Job::Pick(folder.join("Rain.zip").to_str().unwrap().into()));
        assert_eq!(loaded(&news).design, Some([9; 6]));
    }

    #[test]
    fn it_tries_again_by_itself_until_everything_is_saved() {
        let test = Test::new("again");
        let folder = &test.workshop.folder;
        fs::write(folder, "").unwrap();
        let (jobs, waiting) = channel();
        let (mail, news) = Mail::new(HWND::default());
        let workshop = Workshop::new(folder.clone(), mail);
        let thread = std::thread::spawn(move || workshop.run(&waiting));
        jobs.send((1, new(Category::Creamy))).unwrap();
        let next = || news.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(next(), News::Loaded(1, ..)));
        assert!(matches!(next(), News::Done(1)));
        assert!(matches!(next(), News::NotSaved(_)));
        fs::remove_file(folder).unwrap();
        assert!(matches!(next(), News::Saved { .. }));
        assert_eq!(test.files(), ["My sound.zip"]);
        drop(jobs);
        thread.join().unwrap();
    }

    #[test]
    fn a_busy_file_is_opened_a_moment_later() {
        let mut test = Test::new("lock");
        let id = test.make("Rain");
        for looks in [false, true] {
            let mut lock = File::options();
            let lock = lock.read(true).share_mode(0).open(&id).unwrap();
            assert!(is_busy(&switches::load(&id).err().unwrap()));
            let busy = std::thread::spawn(move || {
                std::thread::sleep(SHORT_PAUSE);
                drop(lock);
            });
            if looks {
                assert_eq!(test.names(), ["Rain"]);
            } else {
                assert_eq!(loaded(&test.work(Job::Pick(id.clone()))).name, "Rain");
            }
            busy.join().unwrap();
        }
        assert!(!is_busy(&switches::load("nothing").err().unwrap()));

        // Not for ever, but then the list still has it.
        let lock = File::options().read(true).share_mode(0).open(&id);
        let news = test.work(Job::Pick(id.clone()));
        assert!(matches!(news.as_slice(), [News::Busy(_)]));
        drop(lock);
    }

    #[test]
    fn a_deleted_sound_is_gone() {
        let mut test = Test::new("delete");
        let news = test.work(new(Category::Creamy));
        let id = loaded(&news).id.clone();
        let news = test.work(Job::Delete(id.clone()));
        assert!(matches!(news.as_slice(), [News::Gone(2, gone)] if *gone == id));
        assert!(test.files().is_empty());
        let news = test.work(Job::Pick(id.clone()));
        assert!(matches!(news.as_slice(), [News::Gone(3, gone)] if *gone == id));
    }

    /// A pack can have sliders and still hold more than they make.
    #[test]
    fn a_pack_with_other_sounds_is_never_replaced() {
        let mut test = Test::new("other");
        test.work(new(Category::Creamy));
        let id = test.id();
        let mut pack = fs::read(&id).unwrap();
        let text = b"Designed in Klybbi.";
        let at = pack.windows(text.len()).position(|part| part == text);
        let at = at.unwrap();
        pack[at..at + text.len()].copy_from_slice(b"Recorded by Anna.  ");
        fix_sum(&mut pack);
        fs::write(&id, &pack).unwrap();
        assert!(Profile::from_zip(&pack).is_ok());

        test.work(Job::Pick(id.clone()));
        test.change([3; 6]);
        // The copy can't be saved at first.
        let folder = std::mem::replace(&mut test.workshop.folder, id.clone().into());
        assert!(test.save().is_empty() && !test.workshop.is_saved());
        test.workshop.folder = folder;
        let news = test.save();
        let [News::Saved { before, now }] = news.as_slice() else {
            panic!("not saved");
        };
        assert!(*before == id && *now != id);
        assert_eq!(fs::read(&id).unwrap(), pack);
        assert_eq!(test.files(), ["My sound 2.zip", "My sound.zip"]);

        // The panel hears a moment later that it has another id now.
        test.work(Job::Rename(id.clone(), "Rain".into()));
        assert_eq!(test.work(Job::Change(id.clone(), design([4; 6]))).len(), 1);
        test.save();
        assert_eq!(test.names(), ["My sound", "Rain"]);
        assert_eq!(fs::read(&id).unwrap(), pack);
    }

    /// A zip has a checksum of each file. This writes the right one for the first file, in
    /// both places.
    fn fix_sum(pack: &mut [u8]) {
        let number = |at: usize| u32::from_le_bytes(pack[at..at + 4].try_into().unwrap());
        let (old, size) = (number(14), number(18) as usize);
        let name = usize::from(u16::from_le_bytes(pack[26..28].try_into().unwrap()));
        let mut sum = 0xFFFF_FFFF_u32;
        for byte in &pack[30 + name..30 + name + size] {
            sum ^= u32::from(*byte);
            for _ in 0..8 {
                sum = (sum >> 1) ^ (0xEDB8_8320 * (sum & 1));
            }
        }
        while let Some(at) = pack.windows(4).position(|part| part == old.to_le_bytes()) {
            pack[at..at + 4].copy_from_slice(&(!sum).to_le_bytes());
        }
    }

    #[test]
    fn a_problem_while_saving_is_told_and_the_sound_still_plays() {
        let mut test = Test::new("problem");
        // A file is where the folder should be.
        fs::write(&test.workshop.folder, "").unwrap();
        let news = test.work(new(Category::Creamy));
        assert!(matches!(news.as_slice(), [News::Loaded(..)]));
        test.workshop.save_or_wait_longer();
        assert_eq!(
            test.news.try_iter().count(),
            0,
            "it may work a moment later"
        );
        for _ in 0..20 {
            test.workshop.save_or_wait_longer();
            let news: Vec<_> = test.news.try_iter().collect();
            assert!(matches!(news.as_slice(), [News::NotSaved(_)]));
        }
        assert_eq!(test.workshop.pause, LONGEST_PAUSE);
        fs::remove_file(&test.workshop.folder).unwrap();
        assert!(matches!(test.save().as_slice(), [News::Saved { .. }]));
    }

    #[test]
    fn the_last_change_waits_a_moment_for_other_programs() {
        let mut test = Test::new("busy");
        let folder = test.workshop.folder.clone();
        fs::write(&folder, "").unwrap();
        test.work(new(Category::Creamy));
        let busy = std::thread::spawn(move || {
            std::thread::sleep(SHORT_PAUSE * 2);
            fs::remove_file(folder).unwrap();
        });
        test.workshop.end();
        busy.join().unwrap();
        assert!(test.workshop.is_saved());
        assert_eq!(test.files(), ["My sound.zip"]);
    }

    #[test]
    fn other_files_in_the_folder_are_left_out() {
        let mut test = Test::new("list");
        test.work(new(Category::Creamy));
        for name in ["notes.txt", "broken.zip", "My sound.zip.new"] {
            fs::write(test.workshop.folder.join(name), "not a sound").unwrap();
        }
        fs::create_dir(test.workshop.folder.join("folder.zip")).unwrap();
        assert_eq!(test.names(), ["My sound"]);
        assert!(list(Path::new("no such folder")).is_empty());
    }

    #[test]
    fn the_sounds_live_in_the_documents() {
        let folder = folder();
        assert!(folder.is_absolute(), "{}", folder.display());
        assert!(folder.ends_with("Klybbi Sounds"));
    }

    /// Run it by hand after a change to `recycle`, and look in the Recycle Bin.
    #[test]
    #[ignore = "it leaves a file in the Recycle Bin of this PC"]
    fn a_deleted_file_can_be_brought_back() {
        // SAFETY: called once, at the start of the thread of this test.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let file = std::env::temp_dir().join("Klybbi Recycle Bin test.zip");
        fs::write(&file, "a test of Klybbi").unwrap();
        assert!(recycle(&file));
        assert!(!file.exists());
        assert!(!recycle(&file), "it isn't there any more");
    }

    /// Whatever people type, the sound can be opened again and has the same name.
    #[test]
    fn a_name_can_be_in_any_language() {
        let mut test = Test::new("languages");
        test.work(new(Category::Quiet));
        let longest = "🌧".repeat(60);
        for name in [
            "Дождь",
            "雨の音",
            "Mưa rơi",
            "🌧️ Rain",
            "\"Rain\" 'n' \\ sun",
            "a = [1] # b",
            &longest,
        ] {
            assert_eq!(klybbi_link::tidy(name).unwrap(), name);
            test.rename(name);
            let news = test.save();
            assert!(matches!(news.as_slice(), [News::Saved { .. }]), "{name}");
            assert_eq!(test.names(), [name]);
        }
    }

    #[test]
    fn every_name_can_be_a_file_name() {
        for (name, file) in [
            ("Soft rain", "Soft rain"),
            ("a/b\\c:d*e?\"<|>", "abcde"),
            ("..", "Sound"),
            ("???", "Sound"),
            (" Thock. ", "Thock"),
            ("con", "Sound con"),
            ("Lpt1.zip", "Sound Lpt1.zip"),
            ("Common", "Common"),
            ("..\\..\\evil", "evil"),
            ("Kopi ñ", "Kopi ñ"),
        ] {
            assert_eq!(file_name(name), file, "{name}");
        }
        assert!(fits(Path::new("a/Rain 12.zip"), "rain"));
        assert!(!fits(Path::new("a/Rainbow.zip"), "rain"));
        assert!(!fits(Path::new("a/Rain x.zip"), "rain"));
    }
}
