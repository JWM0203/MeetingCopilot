#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, RichText, Sense,
    Stroke, Ui, ViewportCommand as Cmd,
};
use meeting_copilot_native::{ai, asr, data::*, legacy, platform};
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
    let (mut cfg, mut book) = if demo {
        (Config::default(), Book::default())
    } else {
        (
            Config::load()
                .map_err(|_| "配置无法解密，已保留原数据。Cannot read the local settings.")?,
            Book::load()
                .map_err(|_| "会话文件无法读取，已保留原数据。Cannot read the sessions file.")?,
        )
    };
    let mut restored = 0;
    let mut restore_failed = false;
    let mut keys_to_reenter = 0;
    let mut settings_restored = false;
    if !demo {
        if let Some(dir) = electron_home() {
            let fresh_book = !home().join("sessions.json").try_exists().unwrap_or(true);
            match legacy::merge_history(&dir, &book, fresh_book) {
                Ok(Some((merged, count))) => {
                    if merged.save().is_ok() {
                        book = merged;
                        restored = count;
                    } else {
                        restore_failed = true;
                    }
                }
                Ok(None) => {}
                Err(_) => restore_failed = true,
            }
            if matches!(Config::exists(), Ok(false)) {
                match legacy::read_settings(&dir, cfg.clone()) {
                    Ok(Some((mut imported, review))) => {
                        imported.pre_wizard = true;
                        if std::env::var_os("MC_TRACE_LEGACY_STARTUP").is_some() {
                            eprintln!("MeetingCopilot migration saving compatible settings");
                        }
                        match imported.save() {
                            Ok(()) => {
                                keys_to_reenter = review.keys_to_reenter;
                                settings_restored = true;
                                cfg = imported;
                            }
                            Err(e) => {
                                eprintln!(
                                    "MeetingCopilot migration settings write: {:?}",
                                    e.kind()
                                );
                                restore_failed = true;
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        eprintln!("MeetingCopilot migration settings read: {:?}", e.kind());
                        restore_failed = true;
                    }
                }
            }
        }
    }
    if book.electron_imported && !cfg.setup && cfg.setup_step == 0 && cfg.plan.is_empty() {
        cfg.pre_wizard = true;
    }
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
            let mut desk = Desk::new(cc, cfg, book, demo, record);
            if restore_failed {
                let msg = desk.t(
                    "部分旧版数据未能恢复，原文件未改动。请在资料库查看导入选项。",
                    "Some legacy data could not be restored. Originals are unchanged. See Files for import options.",
                );
                desk.note(msg);
            } else if keys_to_reenter > 0 {
                let msg = desk.t(
                    "已恢复兼容数据，部分服务密钥需重新填写。",
                    "Compatible data restored. Some provider keys must be entered again.",
                );
                desk.note(msg);
            } else if restored > 0 {
                desk.note(if desk.cfg.ui_en {
                    format!("Restored {restored} legacy meetings. Originals are unchanged.")
                } else {
                    format!("已恢复 {restored} 个旧版会话，原文件未改动。")
                });
            } else if settings_restored {
                let msg = desk.t("已恢复旧版兼容设置。", "Compatible Electron settings restored.");
                desk.note(msg);
            }
            Ok(Box::new(desk))
        }),
    )
    .map_err(|e| e.to_string())
}
fn main() {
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
