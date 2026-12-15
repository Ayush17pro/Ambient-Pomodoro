//! System tray icon, its menu, and display-change notifications.
//!
//! A dedicated thread owns a hidden window with a message loop. That window
//! receives the broadcast display/DPI messages, so the app never polls.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

use crate::timer::Clock;
use std::thread::{self, JoinHandle};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::icon;
use super::win::hicon_from_rgba;

const WM_APP_TRAY: u32 = 0x8000 + 1;
const TRAY_ID: u32 = 1;

const MENU_SHOW: usize = 1;
const MENU_TOGGLE: usize = 2;
const MENU_RESET: usize = 3;
const MENU_SETTINGS: usize = 4;
const MENU_QUIT: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Show,
    ToggleTimer,
    /// The tray acted on the timer by itself; the window only needs to sync.
    TimerSynced,
    ResetTimer,
    OpenSettings,
    Quit,
    DisplayChanged,
}

pub struct TrayShared {
    pub running: AtomicBool,
    pub hwnd: AtomicIsize,
    /// The timer window, so the tray can restore it while it is hidden.
    pub main_hwnd: AtomicIsize,
    pub icon_added: AtomicBool,
    tx: Sender<Event>,
    ctx: egui::Context,
    /// Lets the tray start, pause and reset the timer without a repaint.
    clock: Mutex<Option<Arc<Clock>>>,
}

fn shared_slot() -> &'static OnceLock<Arc<TrayShared>> {
    static SLOT: OnceLock<Arc<TrayShared>> = OnceLock::new();
    &SLOT
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Tray {
    pub events: Receiver<Event>,
    shared: Arc<TrayShared>,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    pub fn start(ctx: egui::Context) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(TrayShared {
            running: AtomicBool::new(false),
            hwnd: AtomicIsize::new(0),
            main_hwnd: AtomicIsize::new(0),
            icon_added: AtomicBool::new(false),
            tx,
            ctx: ctx.clone(),
            clock: Mutex::new(None),
        });
        if shared_slot().set(Arc::clone(&shared)).is_err() {
            return None;
        }
        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("platform".into())
            .spawn(move || {
                if let Err(err) = run(thread_shared) {
                    eprintln!("tray error: {err}");
                }
            })
            .ok()?;

        Some(Self {
            events: rx,
            shared,
            thread: Some(handle),
        })
    }

    pub fn set_running(&self, running: bool) {
        self.shared.running.store(running, Ordering::Relaxed);
    }

    pub fn set_main_hwnd(&self, hwnd: isize) {
        self.shared.main_hwnd.store(hwnd, Ordering::Relaxed);
    }

    pub fn attach_clock(&self, clock: Arc<Clock>) {
        *self.shared.clock.lock().unwrap() = Some(clock);
    }

    pub fn quit(&self) {
        let hwnd = self.shared.hwnd.load(Ordering::Relaxed);
        if hwnd != 0 {
            unsafe {
                let _ = PostMessageW(HWND(hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.quit();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

unsafe fn add_icon(hwnd: HWND, shared: &TrayShared) {
    let size = 32usize;
    let icon_handle = hicon_from_rgba(&icon::icon_rgba(size), size as u32).unwrap_or(0);
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: windows::Win32::UI::WindowsAndMessaging::HICON(icon_handle as *mut _),
        ..Default::default()
    };
    let tip = wide("Ambient Pomodoro");
    let len = tip.len().min(nid.szTip.len());
    nid.szTip[..len].copy_from_slice(&tip[..len]);
    let ok = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
    shared.icon_added.store(ok, Ordering::Relaxed);
}

unsafe fn remove_icon(hwnd: HWND, shared: &TrayShared) {
    if !shared.icon_added.swap(false, Ordering::Relaxed) {
        return;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn show_main_window(shared: &TrayShared) {
    let main = shared.main_hwnd.load(Ordering::Relaxed);
    if main != 0 {
        unsafe {
            let main = HWND(main as *mut _);
            let _ = ShowWindow(main, SW_SHOW);
            let _ = SetForegroundWindow(main);
        }
    }
}

unsafe fn show_menu(hwnd: HWND, shared: &TrayShared) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let running = shared.running.load(Ordering::Relaxed);
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        MENU_SHOW,
        PCWSTR(wide("Show Timer").as_ptr()),
    );
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        MENU_SETTINGS,
        PCWSTR(wide("Open Settings").as_ptr()),
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let toggle = if running {
        "Pause Timer"
    } else {
        "Start Timer"
    };
    let toggle_wide = wide(toggle);
    let _ = AppendMenuW(menu, MF_STRING, MENU_TOGGLE, PCWSTR(toggle_wide.as_ptr()));
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        MENU_RESET,
        PCWSTR(wide("Reset Session").as_ptr()),
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR(wide("Exit").as_ptr()));

    let mut point = windows::Win32::Foundation::POINT::default();
    let _ = GetCursorPos(&mut point);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
        point.x,
        point.y,
        0,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(shared) = shared_slot().get() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    if msg == WM_APP_TRAY {
        match lparam.0 as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                // Restore the window here: a hidden window receives no repaints,
                // so the app itself could not act on the request.
                show_main_window(shared);
                let _ = shared.tx.send(Event::Show);
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd, shared),
            _ => {}
        }
        shared.ctx.request_repaint();
        return LRESULT(0);
    }
    match msg {
        WM_COMMAND => {
            // For menu items the id is in the low word of wParam.
            let id = wparam.0 & 0xFFFF;
            let _ = lparam;
            let clock = shared.clock.lock().unwrap().clone();
            match id {
                MENU_TOGGLE => {
                    if let Some(clock) = clock {
                        // Acts immediately, even while the window is hidden.
                        clock.toggle();
                        shared
                            .running
                            .store(clock.snapshot().running, Ordering::Relaxed);
                        // Let the window follow the new state (compact / ready).
                        let _ = shared.tx.send(Event::TimerSynced);
                    } else {
                        let _ = shared.tx.send(Event::ToggleTimer);
                    }
                }
                MENU_RESET => {
                    if let Some(clock) = clock {
                        clock.reset();
                    } else {
                        let _ = shared.tx.send(Event::ResetTimer);
                    }
                }
                MENU_SHOW => {
                    let _ = shared.tx.send(Event::Show);
                }
                MENU_SETTINGS => {
                    // Wake the window first so the app can create the settings view.
                    show_main_window(shared);
                    let _ = shared.tx.send(Event::OpenSettings);
                }
                MENU_QUIT => {
                    show_main_window(shared);
                    let _ = shared.tx.send(Event::Quit);
                }
                _ => {}
            }
            shared.ctx.request_repaint();
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            let _ = shared.tx.send(Event::DisplayChanged);
            shared.ctx.request_repaint();
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_icon(hwnd, shared);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run(shared: Arc<TrayShared>) -> windows::core::Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class_name = wide("AmbientPomodoroPlatform");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: HINSTANCE(instance.0),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(wide("Ambient Pomodoro Platform").as_ptr()),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            HINSTANCE(instance.0),
            None,
        )?;
        shared.hwnd.store(hwnd.0 as isize, Ordering::Relaxed);
        add_icon(hwnd, &shared);

        // Re-add the icon when Explorer restarts.
        let taskbar_created = RegisterWindowMessageW(PCWSTR(wide("TaskbarCreated").as_ptr()));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == taskbar_created && taskbar_created != 0 {
                add_icon(hwnd, &shared);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
