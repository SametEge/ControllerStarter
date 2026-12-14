//! Single-file pure-Rust installer and uninstaller (`ControllerStarterSetup.exe`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod install;
mod wizard;

use std::env;
use std::path::PathBuf;

use controller_starter_core::paths::set_app_user_model_id;

#[derive(Debug, Default, PartialEq, Eq)]
struct SetupArgs {
    uninstall: bool,
    quiet: bool,
    lang_override: Option<String>,
    screenshot_out: Option<PathBuf>,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> SetupArgs {
    let mut parsed = SetupArgs::default();
    let mut iter = args.into_iter().skip(1);

    while let Some(arg) = iter.next() {
        let cleaned = arg.trim_start_matches(['/', '-']).to_ascii_lowercase();
        match cleaned.as_str() {
            "uninstall" | "u" => parsed.uninstall = true,
            "quiet" | "silent" | "s" => parsed.quiet = true,
            "lang" => {
                if let Some(val) = iter.next() {
                    parsed.lang_override = Some(val);
                }
            }
            "screenshot" => {
                if let Some(val) = iter.next() {
                    parsed.screenshot_out = Some(PathBuf::from(val));
                }
            }
            _ => {}
        }
    }

    parsed
}

fn main() {
    // Keep payload marker alive in final binary for CI integrity verification.
    let _ = std::hint::black_box(install::payload_marker());
    set_app_user_model_id();

    let args = parse_args(env::args());

    if args.uninstall && args.quiet {
        let _ = install::perform_uninstall();
        return;
    }

    wizard::run_wizard(wizard::WizardOptions {
        uninstall: args.uninstall,
        lang_override: args.lang_override,
        screenshot_out: args.screenshot_out,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_slash_and_dash_installer_flags() {
        let a = parse_args(["setup.exe".into(), "/uninstall".into(), "/quiet".into()]);
        assert!(a.uninstall);
        assert!(a.quiet);

        let b = parse_args([
            "setup.exe".into(),
            "--screenshot".into(),
            "docs/setup-tr.png".into(),
            "--lang".into(),
            "tr".into(),
        ]);
        assert!(!b.uninstall);
        assert_eq!(b.lang_override.as_deref(), Some("tr"));
        assert_eq!(b.screenshot_out, Some(PathBuf::from("docs/setup-tr.png")));
    }
}
