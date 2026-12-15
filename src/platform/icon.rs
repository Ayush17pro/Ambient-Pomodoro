//! The application icon: the uploaded logo, compiled into the executable.
//!
//! `assets/app-icon-256.rgba` is the logo at 256×256 as straight RGBA, so the
//! window, the taskbar and the tray all show the same artwork without decoding
//! an image at start-up. `assets/app-icon.ico` carries the same logo for the
//! executable resource.

const SOURCE: usize = 256;
const SOURCE_RGBA: &[u8] = include_bytes!("../../assets/app-icon-256.rgba");

/// The logo at `size` pixels square, area-averaged from the 256 px source.
pub fn icon_rgba(size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    if size == SOURCE {
        out.copy_from_slice(SOURCE_RGBA);
        return out;
    }
    let scale = SOURCE as f32 / size as f32;
    for y in 0..size {
        let y0 = (y as f32 * scale) as usize;
        let y1 = (((y + 1) as f32 * scale).ceil() as usize).min(SOURCE);
        for x in 0..size {
            let x0 = (x as f32 * scale) as usize;
            let x1 = (((x + 1) as f32 * scale).ceil() as usize).min(SOURCE);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for sy in y0..y1.max(y0 + 1) {
                for sx in x0..x1.max(x0 + 1) {
                    let i = (sy.min(SOURCE - 1) * SOURCE + sx.min(SOURCE - 1)) * 4;
                    for c in 0..4 {
                        acc[c] += SOURCE_RGBA[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let idx = (y * size + x) * 4;
            for c in 0..4 {
                out[idx + c] = (acc[c] / n) as u8;
            }
        }
    }
    out
}

pub fn egui_icon() -> egui::IconData {
    let size = 64;
    egui::IconData {
        rgba: icon_rgba(size),
        width: size as u32,
        height: size as u32,
    }
}
