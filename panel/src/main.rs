//! Klybbi's panel. The engine starts it, tells it what to show, and hears what the user
//! changes. It closes completely, so it uses no memory while nobody looks at it.

// No console window. Debug builds keep it, to see messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod panel;
mod theme;
mod updates;
mod widgets;
mod window;

use eframe::egui::{
    self, Context, Key, RawInput, Rect, Stroke, StrokeKind, Ui, ViewportBuilder, ViewportCommand,
    vec2,
};
use eframe::{App, CreationContext, Frame, NativeOptions, Renderer};
use klybbi_link::{Place, ToPanel, receive, send};
use panel::{Panel, Update};
use std::io::{BufReader, stdin, stdout};
use std::process::{ExitCode, exit};
use std::sync::mpsc::{Receiver, channel};
use theme::{Colors, WIDTH};
use updates::Step;
use window::Window;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        Some(updates::LOOK) => updates::look(),
        Some(updates::UPDATE) => updates::update(),
        _ => {
            show();
            Ok(())
        }
    };
    if let Err(error) = result {
        eprintln!("{error:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn show() {
    let mut line = BufReader::new(stdin());
    let Ok(Some(ToPanel::Open { icon, state })) = receive(&mut line) else {
        tell("Start Klybbi, then click its icon beside the clock.");
        return;
    };

    let mut panel = Panel::new(state);
    let height = height_of(&mut panel);
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Klybbi")
            .with_inner_size(vec2(WIDTH, height))
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top(),
        renderer: Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Klybbi",
        options,
        Box::new(move |creation| {
            let (sender, news) = channel();
            let ctx = creation.egui_ctx.clone();
            std::thread::spawn(move || {
                while let Ok(Some(message)) = receive(&mut line) {
                    let _ = sender.send(message);
                    ctx.request_repaint();
                }
                // The engine closed the panel, or has ended.
                exit(0);
            });
            Ok(Box::new(Corner::new(creation, panel, icon, height, news)))
        }),
    );
    if let Err(error) = result {
        tell(&format!(
            "Klybbi can't show its panel. A new driver for the graphics card may help.\n\n{error}"
        ));
    }
}

fn tell(text: &str) {
    // SAFETY: both texts are valid until the window closes.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("Klybbi"),
            MB_OK | MB_ICONINFORMATION,
        )
    };
}

/// Lays the panel out once without a window, so the window has the right size at once.
fn height_of(panel: &mut Panel) -> f32 {
    let ctx = Context::default();
    theme::install(&ctx);
    let mut height = 0.0;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WIDTH, 2_000.0))),
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| height = panel.ui(ui));
    height
}

/// The window in the corner of the screen.
struct Corner {
    panel: Panel,
    news: Receiver<ToPanel>,
    /// An update that is busy.
    update: Option<Receiver<Step>>,
    window: Option<Window>,
    icon: Option<Place>,
    /// The height and scale that the window has now.
    placed: (f32, f32),
    /// Windows draws round corners and a thin line around the panel.
    round: bool,
    theme: Option<egui::Theme>,
    had_focus: bool,
}

impl Corner {
    fn new(
        creation: &CreationContext<'_>,
        panel: Panel,
        icon: Option<Place>,
        height: f32,
        news: Receiver<ToPanel>,
    ) -> Self {
        theme::install(&creation.egui_ctx);
        if !window::animations() {
            let ctx = &creation.egui_ctx;
            ctx.all_styles_mut(|style| style.animation_time = 0.0);
        }
        let window = Window::of(creation);
        let scale = creation.egui_ctx.pixels_per_point();
        if let Some(window) = window {
            window.place(icon, WIDTH, height, scale);
        }
        creation.egui_ctx.send_viewport_cmd(ViewportCommand::Focus);
        Self {
            panel,
            news,
            update: None,
            window,
            icon,
            placed: (height, scale),
            round: false,
            theme: None,
            had_focus: false,
        }
    }

    /// Clicking somewhere else closes the panel.
    fn close_when_left(&mut self, ctx: &Context) {
        let focused = ctx.input(|input| input.viewport().focused);
        if focused == Some(true) {
            self.had_focus = true;
        } else if focused == Some(false) && self.had_focus {
            exit(0);
        }
    }

    fn follow_update(&mut self, ctx: &Context) {
        if self.panel.update == Update::Asked {
            self.panel.update = Update::Downloading(0);
            self.update = Some(updates::start(ctx));
        }
        while let Some(Ok(step)) = self.update.as_ref().map(Receiver::try_recv) {
            self.panel.update = match step {
                Step::Downloaded(percent) => Update::Downloading(percent),
                Step::Failed => Update::Failed,
            };
        }
    }

    fn follow_theme(&mut self, ctx: &Context) {
        let theme = ctx.theme();
        if self.theme.replace(theme) != Some(theme)
            && let Some(window) = self.window
        {
            let line = Colors::of(theme).line;
            self.round = window.round([line.r(), line.g(), line.b()]);
        }
    }
}

impl App for Corner {
    fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
        while let Ok(ToPanel::Open { state, .. } | ToPanel::Changed(state)) = self.news.try_recv() {
            self.panel.state = state;
        }
        self.follow_update(ctx);
        self.follow_theme(ctx);
        self.close_when_left(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            exit(0);
        }
        let height = self.panel.ui(ui);
        for change in self.panel.changes.drain(..) {
            // The engine has ended, so there is nothing left to control.
            if send(&mut stdout().lock(), &change).is_err() {
                exit(0);
            }
        }
        if !self.round {
            let line = Stroke::new(1.0, widgets::colors(ui).line);
            let window = ui.ctx().content_rect();
            ui.painter()
                .rect_stroke(window, 0.0, line, StrokeKind::Inside);
        }
        let place = (height, ui.ctx().pixels_per_point());
        if place != self.placed
            && let Some(window) = self.window
        {
            self.placed = place;
            window.place(self.icon, WIDTH, place.0, place.1);
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}
