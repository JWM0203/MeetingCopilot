//! macOS integration checks. The default run is offline. No cargo or release target.
#![allow(dead_code)]
mod shield;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, RichText, Sense,
    Stroke, Ui, ViewportCommand as Cmd,
};
use meeting_copilot_native::{ai, asr, data::*, platform};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[path = "../../src/appearance.rs"]
mod appearance;
#[path = "../../src/desk.rs"]
mod desk;
#[path = "../../src/device_preview.rs"]
mod device_preview;
#[path = "../../src/files.rs"]
mod files;
#[path = "../../src/menu.rs"]
mod menu;
#[path = "../../src/paint.rs"]
mod paint;
#[path = "../../src/render.rs"]
mod render;
#[path = "../../src/settings.rs"]
mod settings;
#[path = "../../src/setup.rs"]
mod setup;
#[path = "../../src/showcase.rs"]
mod showcase;
#[path = "../../src/updates.rs"]
mod updates;
use desk::{Desk, Menu, Page};
use paint::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
static PASSED: AtomicBool = AtomicBool::new(false);
struct Check {
    app: Desk,
    launch: Instant,
    capture_start: Option<Instant>,
    peak: f32,
    stop: bool,
    done: Option<Instant>,
    prompted: bool,
}
impl eframe::App for Check {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.update(ctx, frame);
        // The first macOS permission dialog can outlast the entire test clip.
        // Count playback time from the real capture event, not from app launch.
        if self.capture_start.is_none() {
            if self.app.inputs[0].started {
                println!("QA_READY waited={}", self.launch.elapsed().as_secs());
                self.capture_start = Some(Instant::now());
            } else if !self.app.inputs[0].error.is_empty() || self.launch.elapsed().as_secs() >= 120
            {
                println!("QA_RESULT success=false capture_not_ready=true");
                ctx.send_viewport_cmd(Cmd::Close);
                return;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                return;
            }
        }
        let elapsed = self.capture_start.unwrap().elapsed().as_secs();
        self.peak = self.peak.max(self.app.inputs[0].level);
        if elapsed >= 11 && !self.stop {
            println!(
                "QA_AUDIO packets={} peak={:.6} mic={} error={}",
                self.app.inputs[0].frames,
                self.peak,
                self.app.inputs[1].active(),
                self.app.inputs[0].error
            );
            if self.app.inputs[0].active() {
                self.app.capture(0);
            }
            self.stop = true;
        }
        let session = self.app.book.active();
        if self.stop
            && elapsed >= 14
            && !self.prompted
            && !session.segments.is_empty()
            && session.turns.is_empty()
            && self.app.active.is_empty()
        {
            let q = session
                .segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            self.prompted = true;
            self.app.ask("segment", q);
            return;
        }
        let enough = self.app.inputs[0].error.is_empty()
            && self.peak > 0.0
            && !self.app.inputs[1].active()
            && session.segments.iter().any(|s| {
                !s.me
                    && s.translated()
                        .is_some_and(|t| !t.is_empty() && t != s.text.as_str())
            })
            && session
                .turns
                .iter()
                .any(|t| t.status == "done" && !t.text.is_empty());
        if self.done.is_none()
            && (elapsed >= 70
                || (self.stop && enough)
                || (elapsed >= 17 && session.segments.is_empty()))
        {
            println!(
                "QA_RESULT success={enough} manual={} elapsed={elapsed}",
                self.prompted
            );
            for s in &session.segments {
                println!("QA_ASR {} | {:?}", s.text, s.translated())
            }
            for t in &session.turns {
                println!(
                    "QA_ANSWER {} {} {}",
                    t.status,
                    t.text
                        .replace('\n', " ")
                        .chars()
                        .take(250)
                        .collect::<String>(),
                    t.error
                )
            }
            PASSED.store(enough && !self.prompted, Ordering::Relaxed);
            self.done = Some(Instant::now());
        }
        if self.done.is_some_and(|at| at.elapsed().as_secs() > 10) {
            ctx.send_viewport_cmd(Cmd::Close)
        }
    }
}
unsafe extern "C" {
    fn mc_fixture_only() -> bool;
}
fn main() {
    assert!(unsafe { mc_fixture_only() });
    let profile = std::path::PathBuf::from(std::env::var_os("MC_NATIVE_HOME").unwrap());
    assert!(
        profile.is_absolute() && profile.read_dir().unwrap().next().is_none(),
        "Use a fresh, empty directory"
    );
    if std::env::args().nth(1).as_deref() != Some("--paid-audio") {
        shield::run();
        return;
    }
    assert_eq!(std::env::var("MC_QA_PAID").unwrap(), "fixture-only");
    let mut cfg: Config =
        serde_json::from_reader(std::io::stdin()).unwrap_or_else(|_| panic!("Invalid input"));
    cfg.backend = "cloud-realtime".into();
    cfg.setup = true;
    cfg.continuous = true;
    cfg.input_mode = "system".into();
    cfg.ui_en = false;
    cfg.stealth = false;
    cfg.frost = false;
    cfg.alpha = 100;
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MeetingCopilot · Audio QA")
            .with_inner_size([940., 560.])
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true),
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let result = eframe::run_native(
        "MeetingCopilot QA",
        opts,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            let mut app = Desk::new(cc, cfg, Book::default(), false, None);
            app.double = true;
            app.capture(0);
            Ok(Box::new(Check {
                app,
                launch: Instant::now(),
                capture_start: None,
                peak: 0.0,
                stop: false,
                done: None,
                prompted: false,
            }))
        }),
    );
    if result.is_err() || !PASSED.load(Ordering::Relaxed) {
        std::process::exit(1);
    }
}
