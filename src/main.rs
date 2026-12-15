#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod platform;
mod probe;
mod timer;
mod ui;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Only one instance may own the tray icon and configuration file.
fn claim_single_instance() -> bool {
    let name = wide("Local\\AmbientPomodoro.SingleInstance");
    unsafe {
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr()));
        if let Err(err) = handle {
            eprintln!("mutex error: {err}");
            return true;
        }
        // Keep the handle alive for the process lifetime.
        std::mem::forget(handle);
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--probe") {
        probe::run(&args);
        return Ok(());
    }

    if !claim_single_instance() {
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(wide("Ambient Pomodoro is already running.\nLook for its icon in the system tray and the timer in the corner of your screen.").as_ptr()),
                PCWSTR(wide("Ambient Pomodoro").as_ptr()),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        return Ok(());
    }

    let data = config::load();
    let level = if data.display.always_on_top {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    };

    let viewport = egui::ViewportBuilder::default()
        .with_title("Ambient Pomodoro")
        .with_inner_size([ui::floating::WINDOW_W, ui::floating::WINDOW_H])
        .with_min_inner_size([ui::floating::CAPSULE_W, ui::floating::CAPSULE_H])
        .with_max_inner_size([ui::floating::EXPANDED_W, ui::floating::EXPANDED_H])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_minimize_button(false)
        .with_taskbar(true)
        .with_window_level(level)
        .with_icon(std::sync::Arc::new(platform::icon::egui_icon()));

    let options = eframe::NativeOptions {
        viewport,
        centered: false,
        persist_window: false,
        vsync: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Ambient Pomodoro",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
