#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, RichText, Sense,
    Stroke, Ui, ViewportCommand as Cmd,
};
use meeting_copilot_native::{ai, asr, data::*, platform};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
mod appearance;
#[cfg(target_os = "macos")]
mod check_levels;
mod desk;
mod device_preview;
mod files;
mod menu;
mod paint;
#[cfg(target_os = "macos")]
mod provider_import;
mod remote;
mod render;
mod settings;
mod setup;
mod shortcut_ui;
mod showcase;
mod support;
mod updates;
use desk::{Desk, Menu, Page};
use paint::*;

fn launch() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().collect();
    let demo = args.iter().any(|a| a == "--demo");
    #[cfg(target_os = "macos")]
    if !demo && args.iter().any(|a| a == "--check-levels") {
        // An explicit, time-bounded preview. Never load a user profile or an ASR provider.
        return check_levels::run();
    }
    // The native and Electron profiles are separate. Never have two writers
    // replace sessions.json for the same native profile.
    let _lock = if demo {
        None
    } else {
        std::fs::create_dir_all(home())
            .map_err(|_| "无法创建数据目录。Cannot create the data directory.")?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
        let msg =
            "已有窗口运行或数据目录不可用。Check for another instance or profile permissions.";
        let file = options
            .open(home().join("instance.lock"))
            .map_err(|_| msg)?;
        #[cfg(target_os = "macos")]
        file.try_lock().map_err(|_| msg)?;
        Some(file)
    };
    #[cfg(target_os = "macos")]
    if !demo && args.iter().any(|s| s == "--import-meeting-providers") {
        return provider_import::run();
    }
    let record = if demo {
        args.windows(2)
            .find(|a| a[0] == "--record")
            .map(|a| showcase::Recording::new(std::path::PathBuf::from(&a[1])))
    } else {
        None
    };
    let (cfg, book) = if demo {
        (Config::default(), Book::default())
    } else {
        (
            Config::load()
                .map_err(|_| "配置无法解密，已保留原数据。Cannot read the local settings.")?,
            Book::load()
                .map_err(|_| "会话文件无法读取，已保留原数据。Cannot read the sessions file.")?,
        )
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MeetingCopilot")
        .with_inner_size([940., 560.])
        .with_min_inner_size([640., 380.])
        .with_decorations(false)
        .with_taskbar(demo)
        .with_transparent(true)
        .with_resizable(true)
        .with_drag_and_drop(false);
    if !demo {
        viewport = viewport.with_always_on_top()
    }
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../resources/tray/tray@2x.png"))
    {
        viewport = viewport.with_icon(icon)
    }
    let opts = eframe::NativeOptions {
        viewport,
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "MeetingCopilot",
        opts,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            Ok(Box::new(Desk::new(cc, cfg, book, demo, record)))
        }),
    )
    .map_err(|e| e.to_string())
}
fn main() {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args
        .first()
        .is_some_and(|arg| arg == "--install-local-asr-test")
    {
        // Intended for explicit developer testing in an isolated profile.
        // This command performs the same real public downloads as the UI.
        let model = args
            .get(1)
            .and_then(|arg| arg.to_str())
            .and_then(meeting_copilot_native::asr_install::Model::parse);
        let Some(model) = model else {
            eprintln!("Unknown local ASR model");
            std::process::exit(2);
        };
        let flags = args.get(3..).unwrap_or_default();
        let cpu_only = flags.iter().any(|arg| arg == "--cpu-only");
        let prefer_mirror = flags.iter().any(|arg| arg == "--prefer-hf-mirror");
        if std::env::var_os("MC_NATIVE_HOME").is_none()
            || args.get(2).is_none_or(|arg| arg != "--allow-downloads")
            || flags.len() != usize::from(cpu_only) + usize::from(prefer_mirror)
            || (prefer_mirror && !model.supports_mirror())
        {
            eprintln!("Usage (isolated MC_NATIVE_HOME required): --install-local-asr-test MODEL --allow-downloads [--cpu-only] [--prefer-hf-mirror]");
            std::process::exit(2);
        }
        match meeting_copilot_native::asr_install::install_for_test(model, cpu_only, prefer_mirror)
        {
            Ok(path) => println!("Verified local ASR runtime: {}", path.display()),
            Err(error) => {
                eprintln!("Local ASR installation failed: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.first().is_some_and(|arg| arg == "--verify-local-asr") {
        let result = if args.len() == 3 {
            match (args[1].to_str(), args[2].to_str()) {
                (Some(model), Some(python)) => {
                    meeting_copilot_native::asr::verify_local_sample(model, python)
                }
                _ => Err("Invalid local ASR arguments".into()),
            }
        } else {
            Err("Invalid local ASR arguments".into())
        };
        match result {
            Ok(text) => println!("Local ASR offline transcript: {text}"),
            Err(error) => {
                eprintln!("Local ASR verification failed: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(e) = launch() {
        eprintln!("{e}");
        if !std::env::args_os().any(|a| a == "--record" || a == "--import-meeting-providers") {
            rfd::MessageDialog::new()
                .set_title("MeetingCopilot")
                .set_description(e)
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1)
    }
}
