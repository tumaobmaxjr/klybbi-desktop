//! Starts the panel and talks to it. Only the engine and the panel it started hold the
//! line between them, so no other program can listen or send commands.
//!
//! All of it happens on other threads. A slow start or a panel that hangs can never make
//! the main thread wait, which hears the keys.

use crate::app::News;
use crate::mail::Mail;
use anyhow::{Context, Result};
use klybbi_link::{ToEngine, ToPanel, receive, send};
use std::io::BufReader;
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

const PROGRAM: &str = "klybbi-panel.exe";

/// An open panel. Dropping it closes the panel.
pub struct Panel(Sender<ToPanel>);

impl Panel {
    /// `number` comes back in the news from this panel, to tell it from an older one.
    pub fn open(first: ToPanel, news: &Mail<News>, number: u64) -> Self {
        let (to_panel, messages) = channel();
        let _ = to_panel.send(first);
        let news = news.clone();
        std::thread::spawn(move || {
            let result = run(messages, &news);
            news.send(News::PanelClosed(number));
            if let Err(error) = result {
                crate::show_error(&format!("{error:#}"));
            }
        });
        Self(to_panel)
    }

    pub fn send(&self, message: ToPanel) {
        let _ = self.0.send(message);
    }
}

/// Asks for the newest version. The engine has no internet code, so the panel's program does
/// it, without a window. Without internet, there is no news.
pub fn look_for_updates(news: &Mail<News>) {
    let news = news.clone();
    std::thread::spawn(move || {
        let answer = std::env::current_exe().and_then(|program| {
            Command::new(program.with_file_name(PROGRAM))
                .arg("--look")
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW.0)
                .output()
        });
        if let Ok(answer) = answer
            && answer.status.success()
        {
            let version = String::from_utf8_lossy(&answer.stdout).trim().into();
            news.send(News::Newest(version));
        }
    });
}

/// Runs the panel until it closes.
fn run(messages: Receiver<ToPanel>, news: &Mail<News>) -> Result<()> {
    let program = std::env::current_exe()?.with_file_name(PROGRAM);
    let mut child = Command::new(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .with_context(|| format!("Klybbi can't open its panel. {PROGRAM} may be missing."))?;
    // Without this, Windows may open the panel behind other windows.
    // SAFETY: has no requirements.
    let _ = unsafe { AllowSetForegroundWindow(child.id()) };

    let mut to_panel = child.stdin.take().context("the panel can't listen")?;
    let from_panel = child.stdout.take().context("the panel can't answer")?;
    std::thread::spawn(move || {
        // Ends when the main thread drops its `Panel`, which it also does when the panel
        // closed by itself.
        for message in messages {
            if send(&mut to_panel, &message).is_err() {
                break;
            }
        }
        // The panel sees that its line has closed, and closes too.
        drop(to_panel);
        end(child);
    });
    listen(from_panel, news);
    Ok(())
}

fn listen(from_panel: ChildStdout, news: &Mail<News>) {
    let mut from_panel = BufReader::new(from_panel);
    while let Ok(Some(message)) = receive(&mut from_panel) {
        match message {
            // Loading takes a few milliseconds, so the main thread doesn't do it.
            ToEngine::Pick(id) => {
                if let Ok(profile) = crate::switches::load(&id) {
                    news.send(News::Loaded(id, Box::new(profile)));
                }
            }
            other => news.send(News::FromPanel(other)),
        }
    }
}

/// Waits a second for the panel to close by itself, then ends it.
fn end(mut child: Child) {
    for _ in 0..20 {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}
