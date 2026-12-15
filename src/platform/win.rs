//! Windows integration through the `windows` crate.
//!
//! * monitor enumeration, DPI and work-area aware placement
//! * a generated tray icon (no external image files)
//! * system theme detection
//! * a native context menu for the compact capsule

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, POINT, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, CreateRoundRectRgn, DeleteObject, GetDC, GetMonitorInfoW,
    ReleaseDC, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyMenu, EnumWindows, GetCursorPos,
    GetWindowLongW, GetWindowTextW, PostMessageW, SetForegroundWindow, SetWindowLongW,
    SetWindowPos, TrackPopupMenu, GWL_STYLE, ICONINFO, MF_SEPARATOR, MF_STRING, SWP_FRAMECHANGED,
    SWP_NOMOVE, SWP_NOZORDER, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL, WS_CAPTION,
    WS_THICKFRAME,
};

use windows::Win32::Graphics::Gdi::EnumDisplayMonitors;

#[derive(Clone, Debug)]
pub struct Monitor {
    /// Stable device name such as `\\.\DISPLAY1`.
    pub name: String,
    pub rect: [i32; 4],
    /// Usable work area, already excludes any taskbar on any edge.
    pub work: [i32; 4],
    pub dpi: u32,
    pub primary: bool,
}

impl Monitor {
    pub fn width(&self) -> i32 {
        self.rect[2] - self.rect[0]
    }

    pub fn height(&self) -> i32 {
        self.rect[3] - self.rect[1]
    }

    pub fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }
}

unsafe extern "system" fn enum_monitor(
    handle: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<Monitor>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = GetMonitorInfoW(handle, &mut info.monitorInfo as *mut MONITORINFO);
    if ok.as_bool() {
        let len = info
            .szDevice
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.szDevice.len());
        let name = String::from_utf16_lossy(&info.szDevice[..len]);
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let r = info.monitorInfo.rcMonitor;
        let w = info.monitorInfo.rcWork;
        list.push(Monitor {
            name,
            rect: [r.left, r.top, r.right, r.bottom],
            work: [w.left, w.top, w.right, w.bottom],
            dpi: if dpi_x == 0 { 96 } else { dpi_x },
            primary: info.monitorInfo.dwFlags & 1 != 0,
        });
    }
    TRUE
}

pub fn monitors() -> Vec<Monitor> {
    let mut list: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list.sort_by(|a, b| a.rect[0].cmp(&b.rect[0]));
    list
}

pub fn monitor_named<'a>(list: &'a [Monitor], name: &str) -> Option<&'a Monitor> {
    list.iter().find(|m| m.name == name)
}

pub fn monitor_at(list: &[Monitor], x: i32, y: i32) -> Option<&Monitor> {
    list.iter()
        .find(|m| x >= m.rect[0] && x < m.rect[2] && y >= m.rect[1] && y < m.rect[3])
        .or_else(|| list.iter().find(|m| m.primary))
        .or_else(|| list.first())
}

pub fn fallback_monitor<'a>(list: &'a [Monitor], preferred: Option<&str>) -> Option<&'a Monitor> {
    preferred
        .and_then(|name| monitor_named(list, name))
        .or_else(|| list.iter().find(|m| m.primary))
        .or_else(|| list.first())
}

fn scale_length(logical: f32, dpi: u32) -> i32 {
    (logical * dpi as f32 / 96.0).round().max(0.0) as i32
}

/// Bottom-right of the work area, inset by the margin, in physical pixels.
///
/// `rcWork` already excludes the taskbar wherever it sits, so a top taskbar
/// simply shrinks the usable height at the top.
pub fn anchor(monitor: &Monitor, size: (i32, i32), margin_logical: f32) -> (i32, i32) {
    let margin = scale_length(margin_logical, monitor.dpi);
    let x = monitor.work[2] - size.0 - margin;
    let y = monitor.work[3] - size.1 - margin;
    clamp_position(monitor, (x, y), size)
}

pub fn clamp_position(monitor: &Monitor, pos: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let w = &monitor.work;
    let max_x = (w[2] - size.0).max(w[0]);
    let max_y = (w[3] - size.1).max(w[1]);
    (pos.0.clamp(w[0], max_x), pos.1.clamp(w[1], max_y))
}

/// Resolved placement plus the geometry worth persisting.
#[derive(Clone, Debug)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub monitor: String,
    pub work: [i32; 4],
    pub dpi: u32,
    pub manual: bool,
}

/// Decide where the floating window belongs.
///
/// The default is a bottom-right anchor computed from `rcWork`, so it follows
/// taskbar moves, resolution changes and scaling. A window the user dragged
/// keeps its own corner: when its size changes, the top-left moves so the
/// bottom-right stays where the user put it.
pub fn resolve_placement(
    saved: Option<&crate::config::WindowGeometry>,
    list: &[Monitor],
    preferred: Option<&str>,
    margin: f32,
    size: (i32, i32),
    prev_size: Option<(i32, i32)>,
) -> Option<Placement> {
    if list.is_empty() {
        return None;
    }
    let saved_monitor = saved.and_then(|s| monitor_named(list, &s.monitor));
    let monitor = saved_monitor.or_else(|| fallback_monitor(list, preferred))?;
    let manual = saved.map(|s| s.manual).unwrap_or(false) && saved_monitor.is_some();
    let (x, y) = if manual {
        let s = saved?;
        let (pw, ph) = prev_size.unwrap_or(size);
        clamp_position(monitor, (s.x + (pw - size.0), s.y + (ph - size.1)), size)
    } else {
        // No usable saved position: always recompute from the live work area.
        anchor(monitor, size, margin)
    };
    Some(Placement {
        x,
        y,
        monitor: monitor.name.clone(),
        work: monitor.work,
        dpi: monitor.dpi,
        manual,
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Read `AppsUseLightTheme` from the current user's personalisation key.
pub fn system_is_light() -> bool {
    unsafe {
        let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let value = wide("AppsUseLightTheme");
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        );
        if status.is_ok() {
            data != 0
        } else {
            false
        }
    }
}

pub fn set_app_user_model_id(id: &str) {
    let wide = wide(id);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr()));
    }
}

/// Show a native pop-up menu at the cursor and return the chosen item id.
///
/// Id 0 inserts a separator. The call blocks until the menu is dismissed, which
/// is normal for a track pop-up menu; the timer and audio keep their own
/// threads and are unaffected.
pub fn context_menu(hwnd: isize, items: &[(u32, &str)]) -> Option<u32> {
    if items.is_empty() {
        return None;
    }
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (id, text) in items {
            if *id == 0 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            } else {
                let label = wide(text);
                let _ = AppendMenuW(menu, MF_STRING, *id as usize, PCWSTR(label.as_ptr()));
            }
        }
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() {
            let _ = DestroyMenu(menu);
            return None;
        }
        let window = HWND(hwnd as *mut std::ffi::c_void);
        let _ = SetForegroundWindow(window);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            window,
            None,
        );
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(window, WM_NULL, WPARAM(0), LPARAM(0));
        let id = command.0 as u32;
        if id == 0 {
            None
        } else {
            Some(id & 0xFFFF)
        }
    }
}

struct FindCtx {
    want: Vec<u16>,
    found: isize,
}

unsafe extern "system" fn find_proc(hwnd: HWND, data: LPARAM) -> BOOL {
    let ctx = &mut *(data.0 as *mut FindCtx);
    let mut buf = [0u16; 128];
    let len = GetWindowTextW(hwnd, &mut buf);
    let len = len.max(0) as usize;
    if len + 1 == ctx.want.len() && buf[..len] == ctx.want[..len] {
        ctx.found = hwnd.0 as isize;
        return windows::Win32::Foundation::FALSE;
    }
    TRUE
}

/// The handle of a top-level window with this exact title, if it exists.
pub fn find_window(title: &str) -> Option<isize> {
    let mut ctx = FindCtx {
        want: wide(title),
        found: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(find_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    if ctx.found != 0 {
        Some(ctx.found)
    } else {
        None
    }
}

/// Windows 11 (build 22000+) composites the alpha channel of an OpenGL window
/// reliably, so the transparent padding around a rounded card stays clear.
/// On Windows 10 that padding can be painted opaque black by some graphics
/// drivers, so the window itself is clipped to the card shape instead.
pub fn has_per_pixel_alpha() -> bool {
    unsafe {
        let subkey = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let value = wide("CurrentBuildNumber");
        let mut buf = [0u16; 32];
        let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let status = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        );
        if status.is_ok() {
            let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            let text = String::from_utf16_lossy(&buf[..len]);
            if let Ok(build) = text.trim().parse::<u32>() {
                return build >= 22000;
            }
        }
        true
    }
}

/// Clip the window to a rounded rectangle in physical pixels. The corners
/// outside the region are removed by Windows, so they show the desktop even
/// when the window's own transparent pixels are not composited.
pub fn shape_rounded_region(hwnd: isize, x: i32, y: i32, width: i32, height: i32, radius: i32) {
    if hwnd == 0 || width <= 0 || height <= 0 {
        return;
    }
    unsafe {
        let region =
            CreateRoundRectRgn(x, y, x + width + 1, y + height + 1, radius * 2, radius * 2);
        if region.is_invalid() {
            return;
        }
        let window = HWND(hwnd as *mut std::ffi::c_void);
        if SetWindowRgn(window, region, true) == 0 {
            let _ = DeleteObject(HGDIOBJ(region.0));
        }
    }
}

/// Round the window itself: no non-client frame, and the native corner
/// preference, so the visible card and the window bounds share one shape.
pub fn round_window(hwnd: isize, width: i32, height: i32) {
    unsafe {
        let window = HWND(hwnd as *mut std::ffi::c_void);

        // eframe keeps the caption on child viewports even when the builder
        // asks for none. Strip it here and size the client to the card.
        let style = GetWindowLongW(window, GWL_STYLE);
        let bare = style & !(WS_CAPTION.0 as i32 | WS_THICKFRAME.0 as i32);
        if bare != style {
            SetWindowLongW(window, GWL_STYLE, bare);
            let _ = SetWindowPos(
                window,
                None,
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
        // No non-client frame: the card is the whole window, so no title text
        // or square frame is painted over it.
        let frame: i32 = 1; // DWMNCRP_DISABLED
        let _ = DwmSetWindowAttribute(
            window,
            DWMWINDOWATTRIBUTE(2), // DWMWA_NCRENDERING_POLICY
            &frame as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        // Ask the compositor for round corners where it supports them.
        let preference: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            window,
            DWMWINDOWATTRIBUTE(33), // DWMWA_WINDOW_CORNER_PREFERENCE
            &preference as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Build a Windows icon from straight RGBA pixels.
pub fn hicon_from_rgba(rgba: &[u8], size: u32) -> Option<isize> {
    unsafe {
        let hdc = GetDC(None);
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO {
            bmiHeader: header,
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color =
            CreateDIBSection(hdc, &info, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0).ok()?;
        if bits.is_null() {
            let _ = ReleaseDC(None, hdc);
            return None;
        }
        // DIB is BGRA, the source is RGBA.
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (size * size * 4) as usize);
        for i in 0..(size * size) as usize {
            dst[i * 4] = rgba[i * 4 + 2];
            dst[i * 4 + 1] = rgba[i * 4 + 1];
            dst[i * 4 + 2] = rgba[i * 4];
            dst[i * 4 + 3] = rgba[i * 4 + 3];
        }
        let zero = vec![0u8; ((size * size) / 8) as usize];
        let mask = CreateBitmap(
            size as i32,
            size as i32,
            1,
            1,
            Some(zero.as_ptr() as *const std::ffi::c_void),
        );
        let icon_info = ICONINFO {
            fIcon: TRUE,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        let _ = ReleaseDC(None, hdc);
        icon.map(|i| i.0 as isize)
    }
}

#[allow(dead_code)]
fn _keep_types(_: HBITMAP, _: BOOL) {}
