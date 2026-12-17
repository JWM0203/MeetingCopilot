//! Read only the test app's framebuffer, using the same final paint callback as the app.
//! Check the plain view, protection, an open drawer under protection, and restoration.
use super::*;
use std::time::Duration;
struct GuardCheck {
    app: Desk,
    phase: usize,
    last: Instant,
    pending: bool,
    hold: Duration,
}
impl eframe::App for GuardCheck {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.pending {
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = shot {
                let count = image
                    .pixels
                    .iter()
                    .filter(|p| p.r() > 0 || p.g() > 0 || p.b() > 0)
                    .count();
                let expected = matches!(self.phase, 1 | 2 | 4);
                let status = platform::protected(self.app.hwnd);
                println!(
                    "QA_SHIELD phase={} protection={status:?} colored={count}",
                    self.phase
                );
                if status != Some(expected) || if expected { count != 0 } else { count < 10000 } {
                    std::process::exit(1)
                }
                self.phase += 1;
                self.pending = false;
                self.last = Instant::now();
                match self.phase {
                    1 | 3 | 4 | 5 => {
                        let active = matches!(self.phase, 1 | 4);
                        // Do not persist any preferences or read the login Keychain.
                        self.app.protected = platform::protect(self.app.hwnd, active).ok();
                        self.app.requested_protection = active;
                        self.app.cfg.stealth = active;
                    }
                    2 => self.app.page(Page::Other),
                    _ => {
                        PASSED.store(true, Ordering::Relaxed);
                        ctx.send_viewport_cmd(Cmd::Close);
                        return;
                    }
                }
            }
        }
        self.app.update(ctx, frame);
        if self.last.elapsed() >= self.hold && !self.pending {
            ctx.send_viewport_cmd(Cmd::Screenshot(Default::default()));
            self.pending = true;
        }
        if self.last.elapsed() > self.hold + Duration::from_secs(8) {
            std::process::exit(2)
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}
pub fn run() {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MeetingCopilot · Shield QA")
            .with_inner_size([900., 515.])
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true),
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Shield QA",
        opts,
        Box::new(|cc| {
            fonts(&cc.egui_ctx);
            let mut cfg = Config::default();
            let mut book = Book::default();
            showcase::sample(&mut cfg, &mut book);
            cfg.continuous = false;
            cfg.tray_notice_shown = true;
            cfg.upgrade_notice_shown = true;
            let app = Desk::new(cc, cfg, book, false, None);
            let hold = if std::env::var_os("MC_QA_OBSERVE").is_some() {
                6
            } else {
                1
            };
            Ok(Box::new(GuardCheck {
                app,
                phase: 0,
                last: Instant::now(),
                pending: false,
                hold: Duration::from_secs(hold),
            }))
        }),
    )
    .unwrap();
    assert!(PASSED.load(Ordering::Relaxed));
}
