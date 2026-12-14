//! Build script for `ControllerStarter.exe`.
//!
//! Generates the multi-resolution `app.ico` from the shared procedural vector
//! gamepad artwork and embeds Windows VERSIONINFO + PerMonitorV2 DPI-aware
//! `asInvoker` manifest.

#[allow(dead_code)]
#[path = "../core/src/icons.rs"]
mod icons;

use std::env;
use std::path::PathBuf;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="2.0.0.0" processorArchitecture="*" name="SametEge.ControllerStarter" type="win32"/>
  <description>Controller Starter — Console-like Xbox controller to Steam launcher</description>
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

fn main() {
    println!("cargo:rerun-if-changed=../core/src/icons.rs");
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set by Cargo"));
    let ico_path = out_dir.join("app.ico");
    icons::write_ico_file(&ico_path, icons::IconTheme::Active).expect("failed to generate app.ico");

    if env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().expect("UTF-8 OUT_DIR"));
        res.set("ProductName", "Controller Starter");
        res.set(
            "FileDescription",
            "Launches Steam when an Xbox controller connects and closes the game plus Steam when it disconnects.",
        );
        res.set("CompanyName", "Samet Ege");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 Samet Ege - MIT License",
        );
        res.set("OriginalFilename", "ControllerStarter.exe");
        res.set("InternalName", "ControllerStarter");
        res.set_manifest(MANIFEST);
        res.compile().expect("failed to compile Windows resources");
    }
}
