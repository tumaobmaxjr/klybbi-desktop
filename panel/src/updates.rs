//! The only internet code in Klybbi: looks for a new version, and downloads it when the user
//! asks. It uses Windows' own internet functions, and sends nothing but the request.
//!
//! Both happen in this program without a window, started with `--look` or `--update`. So an
//! update goes on when the panel closes.

use anyhow::{Context as _, Result, bail, ensure};
use eframe::egui::Context;
use klybbi_link::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write, stdout};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::core::{Error, HSTRING, PCWSTR, w};

/// Prints the newest version, or nothing if this is the newest.
pub const LOOK: &str = "--look";
/// Prints how much is downloaded, from 0 to 100, then puts the new version in place.
pub const UPDATE: &str = "--update";

/// The list that Velopack makes with every version.
const LIST: &str = "releases.win.json";
const LARGEST_LIST: usize = 1_000_000;
const LARGEST_UPDATE: usize = 200_000_000;

const WAIT_MS: i32 = 30_000;

/// A place on the internet with the files of the newest version.
struct Source {
    host: &'static str,
    port: u16,
    /// Only tests go without.
    secure: bool,
    folder: &'static str,
}

/// Windows follows GitHub to the real file, but never from a secure to an open connection.
const SOURCE: Source = if cfg!(feature = "local-updates") {
    Source {
        host: "127.0.0.1",
        port: 8123,
        secure: false,
        folder: "/",
    }
} else {
    Source {
        host: "github.com",
        port: INTERNET_DEFAULT_HTTPS_PORT,
        secure: true,
        folder: "/tumaobmaxjr/klybbi-releases/releases/latest/download/",
    }
};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct List {
    assets: Vec<Package>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Package {
    package_id: String,
    version: String,
    r#type: String,
    #[serde(rename = "SHA256")]
    sha256: String,
    size: usize,
}

pub fn look() -> Result<()> {
    if let Some((version, _)) = newest(&SOURCE)? {
        println!("{version}");
    }
    Ok(())
}

pub fn update() -> Result<()> {
    let program = std::env::current_exe()?;
    // Velopack installs Klybbi in `current`, with its own program beside that folder.
    let folder = program.ancestors().nth(2).context("no folder")?;
    let updater = folder.join("Update.exe");
    ensure!(updater.exists(), "Klybbi isn't installed");
    let packages = folder.join("packages");
    fs::create_dir_all(&packages)?;
    let _only_one = lock(&packages.join("klybbi.lock"))?;

    let (version, package) = newest(&SOURCE)?.context("there is no new version")?;
    let mut shown = 0;
    let bytes = download(&SOURCE, version, &package, |done| {
        if done != shown {
            shown = done;
            // The panel may be closed.
            let _ = writeln!(stdout(), "{done}");
        }
    })?;
    let file = save(&packages, version, &bytes)?;

    let mut command = Command::new(updater);
    command.args(["apply", "--silent", "--package"]).arg(file);
    // It starts Klybbi again. The panel only comes back for people who still look at it.
    if writeln!(stdout(), "100").is_ok() {
        command.args(["--", "--open"]);
    }
    command
        .current_dir(folder)
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    Ok(())
}

/// Waits while another update is busy. That one ends all of Klybbi, and so this program.
fn lock(path: &Path) -> Result<File> {
    for _ in 0..600 {
        let mut options = File::options();
        options.write(true).create(true).truncate(true);
        if let Ok(file) = options.share_mode(0).open(path) {
            return Ok(file);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    bail!("another update takes too long")
}

/// The newest version, if it is newer than this one.
fn newest(source: &Source) -> Result<Option<(Version, Package)>> {
    let list = get(source, LIST, LARGEST_LIST, |_| {})?;
    let list: List = serde_json::from_slice(&list)?;
    let versions = list.assets.into_iter().filter_map(|package| {
        let whole = package.package_id == "Klybbi" && package.r#type == "Full";
        let version = package.version.parse().ok()?;
        (whole && version > Version::this()).then_some((version, package))
    });
    Ok(versions.max_by_key(|(version, _)| *version))
}

fn download(
    source: &Source,
    version: Version,
    package: &Package,
    mut show: impl FnMut(usize),
) -> Result<Vec<u8>> {
    ensure!((1..=LARGEST_UPDATE).contains(&package.size), "a wrong size");
    let bytes = get(source, &file_name(version), package.size, |bytes| {
        show(bytes * 100 / package.size);
    })?;
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect();
    ensure!(
        hash.eq_ignore_ascii_case(&package.sha256),
        "the download is damaged"
    );
    Ok(bytes)
}

/// Never the name in the list, which could point to another folder.
fn file_name(version: Version) -> String {
    format!("Klybbi-{version}-full.nupkg")
}

/// Keeps only the new package, because each one is as large as Klybbi itself.
fn save(packages: &Path, version: Version, bytes: &[u8]) -> Result<PathBuf> {
    for old in fs::read_dir(packages)?.flatten() {
        if old.path().extension().is_some_and(|kind| kind == "nupkg") {
            let _ = fs::remove_file(old.path());
        }
    }
    let path = packages.join(file_name(version));
    let mut file = File::create(&path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(path)
}

/// One of WinHTTP's handles.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Result<Self> {
        if handle.is_null() {
            return Err(Error::from_thread().into());
        }
        Ok(Self(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and nothing uses it after this.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Downloads a file. `show` hears how many bytes there are.
fn get(
    source: &Source,
    file: &str,
    largest: usize,
    mut show: impl FnMut(usize),
) -> Result<Vec<u8>> {
    let flags = if source.secure {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };
    let path = HSTRING::from(format!("{}{file}", source.folder));
    // SAFETY: all texts and numbers are valid during each call, and each handle is open
    // until the end of this function. They close in the opposite order.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Klybbi"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, WAIT_MS, WAIT_MS, WAIT_MS, WAIT_MS)?;
        let host = HSTRING::from(source.host);
        let connection = Handle::new(WinHttpConnect(session.0, &host, source.port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;

        let mut status = 0_u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut (size_of::<u32>() as u32),
            std::ptr::null_mut(),
        )?;
        ensure!(status == 200, "the answer is {status}");

        let mut bytes = Vec::new();
        let mut part = vec![0_u8; 64 * 1024];
        loop {
            let mut read = 0;
            let (space, size) = (part.as_mut_ptr().cast(), part.len() as u32);
            WinHttpReadData(request.0, space, size, &raw mut read)?;
            if read == 0 {
                return Ok(bytes);
            }
            bytes.extend_from_slice(&part[..read as usize]);
            ensure!(bytes.len() <= largest, "the file is too large");
            show(bytes.len());
        }
    }
}

/// What the panel hears about an update that it started.
pub enum Step {
    /// How much is downloaded, from 0 to 100.
    Downloaded(u8),
    Failed,
}

/// Starts an update. When it works, Klybbi ends and starts again.
pub fn start(ctx: &Context) -> Receiver<Step> {
    let (steps, news) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let done = listen(|percent| {
            let _ = steps.send(Step::Downloaded(percent));
            ctx.request_repaint();
        });
        if done.is_err() {
            let _ = steps.send(Step::Failed);
            ctx.request_repaint();
        }
    });
    news
}

fn listen(mut hear: impl FnMut(u8)) -> Result<()> {
    let mut child = Command::new(std::env::current_exe()?)
        .arg(UPDATE)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    let output = child.stdout.take().context("it can't answer")?;
    for line in BufReader::new(output).lines() {
        hear(line?.parse()?);
    }
    ensure!(child.wait()?.success(), "the update failed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    const FILE: &[u8] = b"all of Klybbi";
    const HASH: &str = "C93BB57C1DAC2E538F239FE9EA4B2D06ECF9F210C67FE5278C087A1A8A664E75";

    /// Answers one request after the other with these files.
    fn serve(files: Vec<(String, Vec<u8>)>) -> Source {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for connection in server.incoming() {
                let mut connection = connection.unwrap();
                let mut request = [0; 4096];
                let length = connection.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]).into_owned();
                let wanted = request.split(' ').nth(1).unwrap().trim_start_matches('/');
                let file = files.iter().find(|(name, _)| name == wanted);
                let (status, body) = file.map_or((404, &[][..]), |(_, body)| (200, body));
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                connection.write_all(head.as_bytes()).unwrap();
                connection.write_all(body).unwrap();
            }
        });
        Source {
            host: "127.0.0.1",
            port,
            secure: false,
            folder: "/",
        }
    }

    fn package(id: &str, version: &str, kind: &str) -> String {
        format!(
            r#"{{"PackageId":"{id}","Version":"{version}","Type":"{kind}","FileName":"..\\bad.exe","SHA1":"","SHA256":"{HASH}","Size":13}}"#
        )
    }

    fn list(packages: &[String]) -> (String, Vec<u8>) {
        let list = format!(r#"{{"Assets":[{}]}}"#, packages.join(","));
        (LIST.into(), list.into_bytes())
    }

    fn found(packages: &[String]) -> Option<String> {
        let newest = newest(&serve(vec![list(packages)])).unwrap();
        newest.map(|(version, _)| version.to_string())
    }

    #[test]
    fn finds_the_newest_version() {
        let full = |version| package("Klybbi", version, "Full");
        let versions = [full("99.2.0"), full("99.10.0"), full("99.9.9")];
        assert_eq!(found(&versions).as_deref(), Some("99.10.0"));
    }

    #[test]
    fn ignores_what_is_not_a_new_klybbi() {
        let this = Version::this().to_string();
        let versions = [
            package("Klybbi", &this, "Full"),
            package("Klybbi", "0.0.1", "Full"),
            package("Klybbi", "99.0.0", "Delta"),
            package("Another", "99.0.0", "Full"),
            package("Klybbi", "99.0.0-beta", "Full"),
        ];
        assert_eq!(found(&versions), None);
    }

    #[test]
    fn a_wrong_answer_is_an_error() {
        assert!(newest(&serve(vec![])).is_err());
        assert!(newest(&serve(vec![(LIST.into(), b"<html>".to_vec())])).is_err());
    }

    #[test]
    fn only_the_right_file_is_accepted() {
        let version: Version = "99.0.0".parse().unwrap();
        let try_it = |file: &[u8], sha256: &str, size| {
            let source = serve(vec![(file_name(version), file.to_vec())]);
            let package = Package {
                package_id: "Klybbi".into(),
                version: version.to_string(),
                r#type: "Full".into(),
                sha256: sha256.into(),
                size,
            };
            let mut last = 0;
            let bytes = download(&source, version, &package, |percent| last = percent)?;
            assert_eq!(last, 100);
            anyhow::Ok(bytes)
        };
        let size = FILE.len();
        assert_eq!(try_it(FILE, HASH, size).unwrap(), FILE);
        // Damaged, longer or shorter than the list says, and no hash.
        assert!(try_it(b"all of klybbi", HASH, size).is_err());
        assert!(try_it(FILE, HASH, size - 1).is_err());
        assert!(try_it(&FILE[1..], HASH, size).is_err());
        assert!(try_it(FILE, "", size).is_err());
        assert!(try_it(FILE, HASH, 0).is_err());
        assert!(try_it(FILE, HASH, LARGEST_UPDATE + 1).is_err());
    }
}
