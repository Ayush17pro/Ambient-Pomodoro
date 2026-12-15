//! Embeds the Windows resource: the logo icon and the file version metadata.
//!
//! The version text comes from `CARGO_PKG_VERSION`, so `Cargo.toml` stays the
//! single source of truth. The resource compiler ships with the Windows SDK.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app-icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let ico = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("app-icon.ico");
    // Resource script strings treat a backslash as an escape, so double them.
    let ico = ico.to_string_lossy().replace('\\', "\\\\");

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".into());
    let mut parts = version
        .split('.')
        .map(|p| p.parse::<u16>().unwrap_or(0))
        .collect::<Vec<_>>();
    while parts.len() < 4 {
        parts.push(0);
    }
    let quad = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let dotted = format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3]);

    let rc = format!(
        r#"1 ICON "{ico}"

1 VERSIONINFO
FILEVERSION {quad}
PRODUCTVERSION {quad}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Ambient Pomodoro\0"
      VALUE "FileDescription", "Ambient Pomodoro\0"
      VALUE "FileVersion", "{dotted}\0"
      VALUE "InternalName", "ambient-pomodoro\0"
      VALUE "OriginalFilename", "ambient-pomodoro.exe\0"
      VALUE "ProductName", "Ambient Pomodoro\0"
      VALUE "ProductVersion", "{dotted}\0"
      VALUE "LegalCopyright", "MIT Licence\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );

    let rc_path = out_dir.join("app.rc");
    if std::fs::write(&rc_path, rc).is_err() {
        println!("cargo:warning=could not write the resource script; icon skipped");
        return;
    }
    let res_path = out_dir.join("app.res");

    let Some(rc_exe) = find_rc() else {
        println!("cargo:warning=rc.exe not found; icon and version metadata skipped");
        return;
    };

    let output = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .output();

    match output {
        Ok(out) if out.status.success() => {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
        Ok(out) => println!(
            "cargo:warning=rc.exe failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
        Err(err) => println!("cargo:warning=rc.exe could not run: {err}"),
    }
}

/// The newest Windows SDK resource compiler for the host architecture.
fn find_rc() -> Option<PathBuf> {
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    let roots = [
        std::env::var("ProgramFiles(x86)").map(PathBuf::from),
        std::env::var("ProgramFiles").map(PathBuf::from),
    ];
    let mut best: Option<(Vec<u64>, PathBuf)> = None;
    for root in roots.into_iter().flatten() {
        let bin = root.join("Windows Kits").join("10").join("bin");
        let Ok(entries) = std::fs::read_dir(&bin) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let key = name
                .split('.')
                .map(|p| p.parse::<u64>().unwrap_or(0))
                .collect::<Vec<_>>();
            let candidate = entry.path().join(arch).join("rc.exe");
            if candidate.is_file() && best.as_ref().map(|(k, _)| key > *k).unwrap_or(true) {
                best = Some((key, candidate));
            }
        }
    }
    best.map(|(_, path)| path)
}
