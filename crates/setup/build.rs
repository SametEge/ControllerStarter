//! Build script for `ControllerStarterSetup.exe`.
//!
//! 1. Generates multi-resolution `app.ico` from the shared procedural vector
//!    gamepad artwork and embeds Windows VERSIONINFO + `asInvoker` manifest.
//! 2. Locates `ControllerStarter.exe` (via `CONTROLLER_STARTER_APP_EXE` for
//!    two-stage SignPath signing, or `target/release/ControllerStarter.exe`)
//!    plus `LICENSE`, deflate-compresses both into `OUT_DIR` for embedding.

#[allow(dead_code)]
#[path = "../core/src/icons.rs"]
mod icons;

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::DeflateEncoder;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="2.0.0.0" processorArchitecture="*" name="SametEge.ControllerStarterSetup" type="win32"/>
  <description>Installer for Controller Starter</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn compress_bytes(raw: &[u8]) -> Vec<u8> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(raw).expect("deflate write");
    encoder.finish().expect("deflate finish")
}

fn find_app_exe(workspace_root: &Path, profile: &str) -> Option<PathBuf> {
    if let Ok(explicit) = env::var("CONTROLLER_STARTER_APP_EXE") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
        panic!(
            "CONTROLLER_STARTER_APP_EXE points to missing file: {}",
            path.display()
        );
    }

    let release_candidate = workspace_root
        .join("target")
        .join("release")
        .join("ControllerStarter.exe");
    if release_candidate.is_file() {
        return Some(release_candidate);
    }

    if profile != "release" {
        let debug_candidate = workspace_root
            .join("target")
            .join("debug")
            .join("ControllerStarter.exe");
        if debug_candidate.is_file() {
            return Some(debug_candidate);
        }
    }

    None
}

fn main() {
    println!("cargo:rerun-if-changed=../core/src/icons.rs");
    println!("cargo:rerun-if-changed=../../LICENSE");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=CONTROLLER_STARTER_APP_EXE");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set by Cargo"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf();
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_owned());

    // 1. Generate and embed app icon + VERSIONINFO.
    let ico_path = out_dir.join("app.ico");
    icons::write_ico_file(&ico_path, icons::IconTheme::Active).expect("failed to generate app.ico");

    if env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().expect("UTF-8 OUT_DIR"));
        res.set("ProductName", "Controller Starter");
        res.set("FileDescription", "Installer for Controller Starter.");
        res.set("CompanyName", "Samet Ege");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 Samet Ege - MIT License",
        );
        res.set("OriginalFilename", "ControllerStarterSetup.exe");
        res.set("InternalName", "ControllerStarterSetup");
        res.set_manifest(MANIFEST);
        res.compile().expect("failed to compile Windows resources");
    }

    // 2. Embed compressed ControllerStarter.exe + LICENSE payloads.
    let (app_raw, is_placeholder) = match find_app_exe(&workspace_root, &profile) {
        Some(exe_path) => {
            println!("cargo:rerun-if-changed={}", exe_path.display());
            (
                fs::read(&exe_path).expect("failed to read ControllerStarter.exe"),
                false,
            )
        }
        None if profile == "release" => {
            panic!(
                "Release build of ControllerStarterSetup requires ControllerStarter.exe first.\n\
                 Run: cargo build --release -p controller-starter-app\n\
                 Or set CONTROLLER_STARTER_APP_EXE=<path-to-ControllerStarter.exe>."
            );
        }
        None => {
            // Debug/check/test fallback so `cargo test --workspace` works from a cold checkout.
            (b"CONTROLLER_STARTER_DEBUG_PLACEHOLDER".to_vec(), true)
        }
    };

    let license_path = workspace_root.join("LICENSE");
    let license_raw =
        fs::read(&license_path).unwrap_or_else(|_| b"MIT License - Samet Ege\n".to_vec());

    let app_compressed = compress_bytes(&app_raw);
    let license_compressed = compress_bytes(&license_raw);

    fs::write(out_dir.join("app_payload.deflate"), &app_compressed)
        .expect("write app_payload.deflate");
    fs::write(out_dir.join("license_payload.deflate"), &license_compressed)
        .expect("write license_payload.deflate");

    let meta_rs = format!(
        "pub const PAYLOAD_IS_PLACEHOLDER: bool = {is_placeholder};\n\
         pub const APP_RAW_BYTES: usize = {};\n\
         pub const PAYLOAD_MARKER: &str = \"CS2_EMBEDDED_PAYLOAD:ControllerStarter.exe+LICENSE\";\n",
        app_raw.len()
    );
    fs::write(out_dir.join("payload_meta.rs"), meta_rs).expect("write payload_meta.rs");
}
