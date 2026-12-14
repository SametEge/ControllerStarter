//! Bilingual (Turkish / English) localization and Windows UI language detection.

/// User-selected language setting persisted in `config.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageSetting {
    /// Follow the current Windows UI language (`tr` -> Turkish, else English).
    Auto,
    /// Force Turkish.
    Tr,
    /// Force English.
    En,
}

impl LanguageSetting {
    /// Parses a `config.json` language code.
    #[must_use]
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "tr" => Self::Tr,
            "en" => Self::En,
            _ => Self::Auto,
        }
    }

    /// Returns the canonical `config.json` code.
    #[must_use]
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Tr => "tr",
            Self::En => "en",
        }
    }
}

/// Concrete display language used for UI rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedLanguage {
    /// Turkish.
    Tr,
    /// English.
    En,
}

/// Detects the current Windows user UI language (`tr` vs `en`).
#[must_use]
pub fn detect_windows_language() -> ResolvedLanguage {
    #[cfg(windows)]
    {
        // SAFETY: `GetUserDefaultUILanguage` takes no pointers and always
        // returns a valid LANGID. Primary language ID is the low 10 bits;
        // `0x1F` is `LANG_TURKISH`.
        let lang_id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        let primary = lang_id & 0x03FF;
        if primary == 0x1F {
            return ResolvedLanguage::Tr;
        }
        ResolvedLanguage::En
    }

    #[cfg(not(windows))]
    {
        ResolvedLanguage::En
    }
}

/// Resolves a configured language code against the system UI language.
#[must_use]
pub fn resolve_language(code: &str) -> ResolvedLanguage {
    match LanguageSetting::from_code(code) {
        LanguageSetting::Tr => ResolvedLanguage::Tr,
        LanguageSetting::En => ResolvedLanguage::En,
        LanguageSetting::Auto => detect_windows_language(),
    }
}

/// Localized copy table for all UI surfaces (dashboard, settings, tray, installer).
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub app_name: &'static str,
    pub tagline_short: &'static str,
    pub tagline_setup: &'static str,
    pub window_title_settings: &'static str,
    pub window_title_setup: &'static str,
    pub setup_title: &'static str,
    pub uninstall_title: &'static str,

    // Language pills
    pub lang_auto_short: &'static str,
    pub lang_tr_short: &'static str,
    pub lang_en_short: &'static str,

    // Live status card
    pub phase_waiting: &'static str,
    pub phase_active: &'static str,
    pub phase_suspended: &'static str,
    pub phase_paused: &'static str,
    pub phase_closing_fmt: &'static str,
    pub status_controller: &'static str,
    pub status_steam: &'static str,
    pub status_game: &'static str,
    pub steam_running: &'static str,
    pub steam_ready: &'static str,
    pub steam_not_found: &'static str,
    pub game_none: &'static str,
    pub pad_connected: &'static str,
    pub pad_disconnected: &'static str,
    pub battery_wired: &'static str,
    pub battery_full: &'static str,
    pub battery_medium: &'static str,
    pub battery_low: &'static str,
    pub battery_empty: &'static str,
    pub battery_unknown: &'static str,

    // Quick actions
    pub action_pause: &'static str,
    pub action_resume: &'static str,
    pub action_launch_steam: &'static str,
    pub action_open_log: &'static str,

    // Settings sections
    pub section_behavior: &'static str,
    pub section_grace: &'static str,
    pub section_steam: &'static str,
    pub opt_autostart: &'static str,
    pub opt_autostart_hint: &'static str,
    pub opt_big_picture: &'static str,
    pub opt_big_picture_hint: &'static str,
    pub opt_close_games: &'static str,
    pub opt_close_steam: &'static str,
    pub opt_notifications: &'static str,
    pub grace_label: &'static str,
    pub grace_unit_short: &'static str,
    pub grace_hint: &'static str,
    pub steam_path_placeholder: &'static str,
    pub steam_path_detected_prefix: &'static str,
    pub btn_browse: &'static str,
    pub btn_save: &'static str,
    pub btn_install_start: &'static str,
    pub btn_close: &'static str,
    pub btn_cancel: &'static str,
    pub status_saved: &'static str,
    pub status_daemon_offline: &'static str,

    // Tray menu & tooltips
    pub menu_open: &'static str,
    pub menu_launch_steam: &'static str,
    pub menu_open_log: &'static str,
    pub menu_pause: &'static str,
    pub menu_resume: &'static str,
    pub menu_exit: &'static str,
    pub tip_waiting: &'static str,
    pub tip_active: &'static str,
    pub tip_suspended: &'static str,
    pub tip_paused: &'static str,

    // Notifications
    pub notify_started: &'static str,
    pub notify_closed: &'static str,
    pub notify_lost_fmt: &'static str,
    pub notify_launch_failed: &'static str,
    pub notify_steam_missing: &'static str,

    // Installer wizard
    pub setup_location_header: &'static str,
    pub setup_options_header: &'static str,
    pub setup_opt_autostart: &'static str,
    pub setup_opt_desktop: &'static str,
    pub setup_opt_launch: &'static str,
    pub setup_btn_install: &'static str,
    pub setup_btn_done: &'static str,
    pub setup_license_footer: &'static str,
    pub setup_step_stop: &'static str,
    pub setup_step_extract: &'static str,
    pub setup_step_shortcuts: &'static str,
    pub setup_step_register: &'static str,
    pub setup_step_autostart: &'static str,
    pub setup_step_done: &'static str,
    pub setup_done_heading: &'static str,
    pub setup_done_body: &'static str,
    pub setup_failed_title: &'static str,
    pub uninstall_confirm_body: &'static str,
    pub uninstall_btn_confirm: &'static str,
    pub uninstall_done_heading: &'static str,
    pub uninstall_done_body: &'static str,

    // Graphics fallback
    pub gl_error_title: &'static str,
    pub gl_error_body: &'static str,
}

const STRINGS_TR: Strings = Strings {
    app_name: "Controller Starter",
    tagline_short: "Kontrolcünü aç — Steam açılır. Kapat — oyun ve Steam kapanır.",
    tagline_setup: "Xbox kontrolcünü açtığında Steam otomatik açılır.\nKapattığında açık oyun ve Steam nazikçe kapanır.",
    window_title_settings: "Controller Starter",
    window_title_setup: "Controller Starter — Kurulum",
    setup_title: "Controller Starter Kurulumu",
    uninstall_title: "Controller Starter Kaldırma",

    lang_auto_short: "Oto",
    lang_tr_short: "TR",
    lang_en_short: "EN",

    phase_waiting: "HAZIR · KONTROLCÜ BEKLENİYOR",
    phase_active: "OYUN OTURUMU AÇIK",
    phase_suspended: "BEKLEMEDE · KONTROLCÜYÜ KAPATIP AÇ",
    phase_paused: "DURAKLATILDI",
    phase_closing_fmt: "KONTROLCÜ KOPTU · {secs} SN SONRA KAPANACAK",
    status_controller: "Kontrolcüler",
    status_steam: "Steam",
    status_game: "Aktif Oyun",
    steam_running: "Çalışıyor",
    steam_ready: "Hazır",
    steam_not_found: "Bulunamadı",
    game_none: "Algılanan oyun yok",
    pad_connected: "Bağlı",
    pad_disconnected: "Kapalı",
    battery_wired: "Kablolu",
    battery_full: "Dolu",
    battery_medium: "Orta",
    battery_low: "Düşük",
    battery_empty: "Kritik",
    battery_unknown: "Bağlı",

    action_pause: "Duraklat",
    action_resume: "Devam Et",
    action_launch_steam: "Steam'i Aç",
    action_open_log: "Log",

    section_behavior: "DAVRANIŞ & AYARLAR",
    section_grace: "BAĞLANTI KOPMA BEKLEME SÜRESİ",
    section_steam: "STEAM KONUMU",
    opt_autostart: "Windows başlangıcında çalıştır",
    opt_autostart_hint: "Windows Başlangıç uygulamaları listesinde görünür.",
    opt_big_picture: "Steam'i Big Picture modunda aç",
    opt_big_picture_hint: "Kontrolcüyle tam ekran konsol arayüzü.",
    opt_close_games: "Bağlantı kesilince oyunu kapat",
    opt_close_steam: "Bağlantı kesilince Steam'i kapat",
    opt_notifications: "Masaüstü bildirimleri göster",
    grace_label: "Kapatmadan önce bekle",
    grace_unit_short: "sn",
    grace_hint: "Xbox kontrolcüsü 15 dk hareketsizlikte kendini kapatır.",
    steam_path_placeholder: "Boş bırakırsan otomatik bulunur",
    steam_path_detected_prefix: "Oto: ",
    btn_browse: "Gözat...",
    btn_save: "Kaydet",
    btn_install_start: "Kaydet ve Başlat",
    btn_close: "Kapat",
    btn_cancel: "İptal",
    status_saved: "Ayarlar kaydedildi",
    status_daemon_offline: "Arka plan servisi kapalı (bağımsız görünüm)",

    menu_open: "Durum ve Ayarlar...",
    menu_launch_steam: "Steam'i Aç",
    menu_open_log: "Log dosyasını aç",
    menu_pause: "Duraklat",
    menu_resume: "Devam et",
    menu_exit: "Çıkış",
    tip_waiting: "Controller Starter — Hazır, kontrolcü bekleniyor",
    tip_active: "Controller Starter — Oyun oturumu açık",
    tip_suspended: "Controller Starter — Beklemede (kontrolcüyü kapatıp aç)",
    tip_paused: "Controller Starter — Duraklatıldı",

    notify_started: "Kontrolcü bağlandı, Steam açılıyor.",
    notify_closed: "Kontrolcü kapandı, oyun ve Steam kapatıldı.",
    notify_lost_fmt: "Kontrolcü bağlantısı koptu. {secs} saniye içinde geri gelmezse kapatılacak.",
    notify_launch_failed: "Steam başlatılamadı. Ayarlardan Steam yolunu kontrol et.",
    notify_steam_missing: "Steam bulunamadı. Ayarlardan steam.exe yolunu elle seçebilirsin.",

    setup_location_header: "KURULUM KONUMU",
    setup_options_header: "KURULUM SEÇENEKLERİ",
    setup_opt_autostart: "Windows başlangıcında çalıştır",
    setup_opt_desktop: "Masaüstü kısayolu oluştur",
    setup_opt_launch: "Kurulumdan sonra başlat",
    setup_btn_install: "Kur",
    setup_btn_done: "Tamam",
    setup_license_footer: "MIT Lisansı · Samet Ege",
    setup_step_stop: "Çalışan eski sürüm durduruluyor...",
    setup_step_extract: "Uygulama dosyaları kopyalanıyor...",
    setup_step_shortcuts: "Kısayollar oluşturuluyor...",
    setup_step_register: "Windows program kaydı yapılıyor...",
    setup_step_autostart: "Otomatik başlatma ayarlanıyor...",
    setup_step_done: "Kurulum tamamlandı.",
    setup_done_heading: "Kurulum tamamlandı",
    setup_done_body: "Controller Starter kuruldu ve bildirim alanında sessizce çalışmaya hazır.\n\nSimgeyi görev çubuğunda göremiyorsan saatin yanındaki (^) okuna tıklayıp gamepad simgesini aşağı sürükleyerek sabitleyebilirsin.",
    setup_failed_title: "Kurulum başarısız",
    uninstall_confirm_body: "Controller Starter bu bilgisayardan kaldırılsın mı?\n\nOtomatik başlatma kaydı, kısayollar ve kurulum klasörü temizlenecek.",
    uninstall_btn_confirm: "Kaldır",
    uninstall_done_heading: "Controller Starter kaldırıldı",
    uninstall_done_body: "Uygulama ve tüm kısayolları sistemden temizlendi.",

    gl_error_title: "Controller Starter — Grafik Hatası",
    gl_error_body: "Arayüz penceresi açılamadı (OpenGL 2.0+ destekli grafik sürücüsü gerekli).\n\nArka plan tepsi servisi ve --once komutu GPU olmadan çalışmaya devam eder.",
};

const STRINGS_EN: Strings = Strings {
    app_name: "Controller Starter",
    tagline_short: "Turn your controller on — Steam opens. Turn it off — game & Steam close.",
    tagline_setup: "Steam launches automatically when your Xbox controller connects.\nThe running game and Steam close gracefully when it turns off.",
    window_title_settings: "Controller Starter",
    window_title_setup: "Controller Starter — Setup",
    setup_title: "Controller Starter Setup",
    uninstall_title: "Uninstall Controller Starter",

    lang_auto_short: "Auto",
    lang_tr_short: "TR",
    lang_en_short: "EN",

    phase_waiting: "READY · WAITING FOR CONTROLLER",
    phase_active: "GAME SESSION ACTIVE",
    phase_suspended: "ON HOLD · CYCLE CONTROLLER TO RE-ARM",
    phase_paused: "PAUSED",
    phase_closing_fmt: "CONTROLLER LOST · CLOSING IN {secs}S",
    status_controller: "Controllers",
    status_steam: "Steam",
    status_game: "Active Game",
    steam_running: "Running",
    steam_ready: "Ready",
    steam_not_found: "Not found",
    game_none: "No Steam game detected",
    pad_connected: "Connected",
    pad_disconnected: "Off",
    battery_wired: "Wired",
    battery_full: "Full",
    battery_medium: "Med",
    battery_low: "Low",
    battery_empty: "Empty",
    battery_unknown: "On",

    action_pause: "Pause",
    action_resume: "Resume",
    action_launch_steam: "Open Steam",
    action_open_log: "Log",

    section_behavior: "BEHAVIOR & OPTIONS",
    section_grace: "DISCONNECT GRACE PERIOD",
    section_steam: "STEAM EXECUTABLE",
    opt_autostart: "Start with Windows",
    opt_autostart_hint: "Also visible under Windows Startup apps.",
    opt_big_picture: "Open Steam in Big Picture mode",
    opt_big_picture_hint: "Full-screen controller-first Steam UI.",
    opt_close_games: "Close the running game on disconnect",
    opt_close_steam: "Close Steam on disconnect",
    opt_notifications: "Show desktop notifications",
    grace_label: "Wait before closing",
    grace_unit_short: "s",
    grace_hint: "Xbox controllers power themselves off after 15 min idle.",
    steam_path_placeholder: "Leave empty to auto-detect",
    steam_path_detected_prefix: "Auto: ",
    btn_browse: "Browse...",
    btn_save: "Save",
    btn_install_start: "Save & Start",
    btn_close: "Close",
    btn_cancel: "Cancel",
    status_saved: "Settings saved",
    status_daemon_offline: "Background daemon not running (standalone view)",

    menu_open: "Status & Settings...",
    menu_launch_steam: "Open Steam",
    menu_open_log: "Open log file",
    menu_pause: "Pause",
    menu_resume: "Resume",
    menu_exit: "Exit",
    tip_waiting: "Controller Starter — Ready, waiting for a controller",
    tip_active: "Controller Starter — Game session active",
    tip_suspended: "Controller Starter — On hold (cycle the controller)",
    tip_paused: "Controller Starter — Paused",

    notify_started: "Controller connected, launching Steam.",
    notify_closed: "Controller off, game and Steam closed.",
    notify_lost_fmt: "Controller lost. Closing in {secs} seconds unless it comes back.",
    notify_launch_failed: "Steam could not be launched. Check the Steam path in Settings.",
    notify_steam_missing: "Steam was not found. You can pick steam.exe manually in Settings.",

    setup_location_header: "INSTALL LOCATION",
    setup_options_header: "INSTALL OPTIONS",
    setup_opt_autostart: "Start with Windows",
    setup_opt_desktop: "Create a desktop shortcut",
    setup_opt_launch: "Launch after installing",
    setup_btn_install: "Install",
    setup_btn_done: "Done",
    setup_license_footer: "MIT License · Samet Ege",
    setup_step_stop: "Stopping any running instance...",
    setup_step_extract: "Installing application files...",
    setup_step_shortcuts: "Creating shortcuts...",
    setup_step_register: "Registering with Windows...",
    setup_step_autostart: "Configuring autostart...",
    setup_step_done: "Installation complete.",
    setup_done_heading: "Installation complete",
    setup_done_body: "Controller Starter is installed and ready in your notification area.\n\nIf you cannot see the icon, click the (^) arrow next to the clock and drag the gamepad icon onto the taskbar to pin it.",
    setup_failed_title: "Setup failed",
    uninstall_confirm_body: "Remove Controller Starter from this PC?\n\nIts autostart entry, shortcuts, and installation folder will be deleted.",
    uninstall_btn_confirm: "Uninstall",
    uninstall_done_heading: "Controller Starter removed",
    uninstall_done_body: "The application and all of its shortcuts have been removed.",

    gl_error_title: "Controller Starter — Graphics Error",
    gl_error_body: "Could not open the UI window (requires an OpenGL 2.0+ graphics driver).\n\nThe background tray daemon and --once CLI continue to work without a GPU.",
};

/// Returns the static string table for `lang`.
#[must_use]
pub const fn strings_for(lang: ResolvedLanguage) -> &'static Strings {
    match lang {
        ResolvedLanguage::Tr => &STRINGS_TR,
        ResolvedLanguage::En => &STRINGS_EN,
    }
}

/// Formats a template containing `{secs}` with `secs`.
#[must_use]
pub fn format_secs(template: &str, secs: u64) -> String {
    template.replace("{secs}", &secs.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_explicit_and_unknown_language_codes() {
        assert_eq!(resolve_language("tr"), ResolvedLanguage::Tr);
        assert_eq!(resolve_language("EN"), ResolvedLanguage::En);
        assert_eq!(LanguageSetting::from_code("fr"), LanguageSetting::Auto);
        assert_eq!(
            format_secs(strings_for(ResolvedLanguage::En).notify_lost_fmt, 20),
            "Controller lost. Closing in 20 seconds unless it comes back."
        );
    }
}
