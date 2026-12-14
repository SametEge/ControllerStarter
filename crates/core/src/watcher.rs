//! Pure, deterministic controller-to-Steam watcher state machine.
//!
//! All side effects (Steam launch/shutdown, game close, Steam liveness check)
//! go through [`SystemOps`], and time is passed explicitly as [`Instant`], so
//! every state transition can be exhaustively unit-tested in milliseconds.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::xinput::XInputSnapshot;

/// Watcher session lifecycle phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Armed and waiting for an XInput controller to connect.
    Waiting,
    /// A managed game session is active.
    Active,
    /// On hold (user closed Steam manually, startup pad ignored, or launch failed).
    /// Waits for the controller to stay disconnected past the grace period before re-arming.
    Suspended,
}

/// High-level transition event returned by [`Watcher::tick`] or [`Watcher::manual_launch_steam`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatcherEvent {
    /// Controller transitioned from disconnected to connected.
    Connected,
    /// Controller disappeared while a session was active; disconnect countdown started.
    Lost,
    /// Steam was launched and a managed session entered `Active`.
    Started,
    /// Disconnect grace elapsed; games and/or Steam were closed and watcher re-armed.
    Closed,
    /// Steam could not be launched; watcher entered `Suspended` until pad cycles.
    LaunchFailed,
    /// User quit Steam manually while controller remained on; watcher entered `Suspended`.
    SteamQuit,
}

/// System operations invoked by the state machine.
pub trait SystemOps {
    /// Returns `true` if `steam.exe` is currently running.
    fn is_steam_running(&self) -> bool;
    /// Attempts to launch Steam (or focus Big Picture). Returns `true` on success.
    fn launch_steam(&mut self) -> bool;
    /// Closes running Steam games gracefully (then force after timeout).
    fn stop_games(&mut self);
    /// Shuts down Steam cleanly (then force after timeout).
    fn stop_steam(&mut self);
    /// Logs an informational message.
    fn log_info(&self, message: &str);
}

/// Deterministic watcher state machine.
#[derive(Debug, Clone)]
pub struct Watcher {
    phase: Phase,
    connected_since: Option<Instant>,
    disconnected_since: Option<Instant>,
    steam_missing_since: Option<Instant>,
    session_started_at: Option<Instant>,
    steam_launched_by_us: bool,
    paused: bool,
    connected: bool,
    pad_count: u8,
}

impl Default for Watcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Watcher {
    /// Creates a fresh watcher in [`Phase::Waiting`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            phase: Phase::Waiting,
            connected_since: None,
            disconnected_since: None,
            steam_missing_since: None,
            session_started_at: None,
            steam_launched_by_us: false,
            paused: false,
            connected: false,
            pad_count: 0,
        }
    }

    /// Initializes startup state based on whether a pad is already connected at launch.
    pub fn init_startup(
        &mut self,
        initial_xinput: &XInputSnapshot,
        config: &Config,
        ops: &dyn SystemOps,
    ) {
        self.pad_count = initial_xinput.connected_count();
        self.connected = self.pad_count > 0;

        if self.connected {
            if config.launch_if_controller_already_connected_at_startup {
                ops.log_info("Controller already connected at startup; Steam will be launched.");
            } else {
                ops.log_info(
                    "Controller already connected at startup; waiting for a reconnect before launching Steam.",
                );
                self.phase = Phase::Suspended;
            }
        }
    }

    /// Current lifecycle phase.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether automation is currently paused.
    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    /// Sets the paused state.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Whether any controller was connected on the most recent tick.
    #[must_use]
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Number of pads seen on the most recent tick.
    #[must_use]
    pub const fn pad_count(&self) -> u8 {
        self.pad_count
    }

    /// If the session is `Active` and the controller is currently disconnected,
    /// returns the remaining grace countdown in whole seconds.
    #[must_use]
    pub fn disconnect_countdown_secs(&self, now: Instant, config: &Config) -> Option<u64> {
        if self.paused || self.phase != Phase::Active || self.connected {
            return None;
        }
        let since = self.disconnected_since?;
        let grace = Duration::from_secs(config.safe_disconnect_grace_secs());
        let elapsed = now.saturating_duration_since(since);
        Some(grace.saturating_sub(elapsed).as_secs())
    }

    /// Handles a user-initiated manual "Open Steam" button / tray menu click.
    ///
    /// - If a controller is connected and the watcher is not paused (`Waiting`
    ///   or `Suspended`), launching Steam transitions into a managed [`Phase::Active`]
    ///   session so turning the controller off later closes the game and Steam.
    /// - If no controller is connected or the watcher is paused, Steam is
    ///   launched without entering [`Phase::Active`] so it will not immediately
    ///   auto-close.
    pub fn manual_launch_steam(
        &mut self,
        now: Instant,
        ops: &mut dyn SystemOps,
    ) -> Option<WatcherEvent> {
        ops.log_info("Manual Steam launch requested.");
        if !ops.launch_steam() {
            return Some(WatcherEvent::LaunchFailed);
        }

        if self.connected && !self.paused {
            self.steam_launched_by_us = true;
            self.phase = Phase::Active;
            self.session_started_at = Some(now);
            self.steam_missing_since = None;
            self.disconnected_since = None;
            return Some(WatcherEvent::Started);
        }

        None
    }

    /// Advances the state machine by one tick at timestamp `now`.
    pub fn tick(
        &mut self,
        now: Instant,
        xinput: &XInputSnapshot,
        config: &Config,
        ops: &mut dyn SystemOps,
    ) -> Option<WatcherEvent> {
        let pad_count = xinput.connected_count();
        let connected = pad_count > 0;
        let was_connected = self.connected;
        let mut event = None;

        self.connected = connected;
        self.pad_count = pad_count;

        if connected {
            self.disconnected_since = None;
            if self.connected_since.is_none() {
                self.connected_since = Some(now);
            }
            if !was_connected {
                event = Some(WatcherEvent::Connected);
            }
        } else {
            self.connected_since = None;
            if self.disconnected_since.is_none() {
                self.disconnected_since = Some(now);
                if self.phase == Phase::Active && !self.paused {
                    ops.log_info(&format!(
                        "Controller lost; closing in {}s unless it comes back.",
                        config.safe_disconnect_grace_secs()
                    ));
                    event = Some(WatcherEvent::Lost);
                }
            }
        }

        if self.paused {
            return event;
        }

        let debounce = Duration::from_secs(config.safe_connect_debounce_secs());
        let grace = Duration::from_secs(config.safe_disconnect_grace_secs());

        match self.phase {
            Phase::Waiting => {
                if connected
                    && let Some(since) = self.connected_since
                    && now.saturating_duration_since(since) >= debounce
                {
                    ops.log_info("--- Controller connected ---");
                    if ops.launch_steam() {
                        self.steam_launched_by_us = true;
                        self.phase = Phase::Active;
                        self.session_started_at = Some(now);
                        self.steam_missing_since = None;
                        event = Some(WatcherEvent::Started);
                    } else {
                        self.phase = Phase::Suspended;
                        event = Some(WatcherEvent::LaunchFailed);
                    }
                }
            }

            Phase::Active => {
                if !connected
                    && let Some(since) = self.disconnected_since
                    && now.saturating_duration_since(since) >= grace
                {
                    ops.log_info("--- Controller disconnected ---");

                    if config.close_games_on_disconnect {
                        ops.stop_games();
                    } else {
                        ops.log_info("closeGamesOnDisconnect is false, leaving games running.");
                    }

                    if !config.close_steam_on_disconnect {
                        ops.log_info("closeSteamOnDisconnect is false, leaving Steam running.");
                    } else if config.close_steam_only_if_launched_by_this_tool
                        && !self.steam_launched_by_us
                    {
                        ops.log_info("Steam was not launched by this tool, leaving it running.");
                    } else {
                        ops.stop_steam();
                    }

                    self.phase = Phase::Waiting;
                    self.steam_launched_by_us = false;
                    self.steam_missing_since = None;
                    self.session_started_at = None;
                    event = Some(WatcherEvent::Closed);
                } else if connected
                    && let Some(started) = self.session_started_at
                    && now.saturating_duration_since(started) >= Duration::from_secs(45)
                {
                    if ops.is_steam_running() {
                        self.steam_missing_since = None;
                    } else if self.steam_missing_since.is_none() {
                        self.steam_missing_since = Some(now);
                    } else if let Some(missing_since) = self.steam_missing_since
                        && now.saturating_duration_since(missing_since) >= Duration::from_secs(10)
                    {
                        ops.log_info(
                            "Steam was closed manually; suspending until the controller reconnects.",
                        );
                        self.phase = Phase::Suspended;
                        self.steam_launched_by_us = false;
                        self.steam_missing_since = None;
                        event = Some(WatcherEvent::SteamQuit);
                    }
                }
            }

            Phase::Suspended => {
                if !connected
                    && let Some(since) = self.disconnected_since
                    && now.saturating_duration_since(since) >= grace
                {
                    ops.log_info("Controller is off; armed again.");
                    self.phase = Phase::Waiting;
                }
            }
        }

        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xinput::{PadBattery, PadSlot};

    struct FakeOps {
        steam_running: bool,
        launch_succeeds: bool,
        launches: u32,
        games_stopped: u32,
        steam_stopped: u32,
    }

    impl FakeOps {
        fn new() -> Self {
            Self {
                steam_running: false,
                launch_succeeds: true,
                launches: 0,
                games_stopped: 0,
                steam_stopped: 0,
            }
        }
    }

    impl SystemOps for FakeOps {
        fn is_steam_running(&self) -> bool {
            self.steam_running
        }
        fn launch_steam(&mut self) -> bool {
            if self.launch_succeeds {
                self.launches += 1;
                self.steam_running = true;
                true
            } else {
                false
            }
        }
        fn stop_games(&mut self) {
            self.games_stopped += 1;
        }
        fn stop_steam(&mut self) {
            self.steam_stopped += 1;
            self.steam_running = false;
        }
        fn log_info(&self, _message: &str) {}
    }

    fn snap(connected: bool) -> XInputSnapshot {
        let mut s = XInputSnapshot::default();
        if connected {
            s.slots[0] = PadSlot {
                index: 0,
                connected: true,
                battery: Some(PadBattery::Full),
            };
        }
        s
    }

    #[test]
    fn connect_debounce_active_blip_recovery_and_graceful_shutdown() {
        let cfg = Config {
            connect_debounce_seconds: 2,
            disconnect_grace_seconds: 20,
            ..Config::default()
        };
        let mut ops = FakeOps::new();
        let mut watcher = Watcher::new();
        let t0 = Instant::now();

        // First connect tick starts debounce.
        assert_eq!(
            watcher.tick(t0, &snap(true), &cfg, &mut ops),
            Some(WatcherEvent::Connected)
        );
        assert_eq!(watcher.phase(), Phase::Waiting);

        // After 2 seconds, launches Steam and enters Active.
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(2), &snap(true), &cfg, &mut ops),
            Some(WatcherEvent::Started)
        );
        assert_eq!(watcher.phase(), Phase::Active);
        assert_eq!(ops.launches, 1);

        // Brief 5-second blip should NOT close anything once pad returns.
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(10), &snap(false), &cfg, &mut ops),
            Some(WatcherEvent::Lost)
        );
        assert_eq!(
            watcher.disconnect_countdown_secs(t0 + Duration::from_secs(15), &cfg),
            Some(15)
        );
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(15), &snap(true), &cfg, &mut ops),
            Some(WatcherEvent::Connected)
        );
        assert_eq!(watcher.phase(), Phase::Active);
        assert_eq!(ops.games_stopped, 0);

        // Full disconnect for 20s closes games + Steam and re-arms Waiting.
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(30), &snap(false), &cfg, &mut ops),
            Some(WatcherEvent::Lost)
        );
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(50), &snap(false), &cfg, &mut ops),
            Some(WatcherEvent::Closed)
        );
        assert_eq!(watcher.phase(), Phase::Waiting);
        assert_eq!(ops.games_stopped, 1);
        assert_eq!(ops.steam_stopped, 1);
    }

    #[test]
    fn user_quitting_steam_suspends_until_controller_cycles() {
        let cfg = Config {
            connect_debounce_seconds: 0,
            disconnect_grace_seconds: 10,
            ..Config::default()
        };
        let mut ops = FakeOps::new();
        let mut watcher = Watcher::new();
        let t0 = Instant::now();

        assert_eq!(
            watcher.tick(t0, &snap(true), &cfg, &mut ops),
            Some(WatcherEvent::Started)
        );

        // User closes Steam manually at +50s.
        ops.steam_running = false;
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(50), &snap(true), &cfg, &mut ops),
            None
        );
        assert_eq!(watcher.phase(), Phase::Active);

        // Still gone 10s later -> Suspended (does NOT relaunch).
        assert_eq!(
            watcher.tick(t0 + Duration::from_secs(60), &snap(true), &cfg, &mut ops),
            Some(WatcherEvent::SteamQuit)
        );
        assert_eq!(watcher.phase(), Phase::Suspended);
        assert_eq!(ops.launches, 1);

        // Turning pad off for 10s re-arms Waiting.
        watcher.tick(t0 + Duration::from_secs(70), &snap(false), &cfg, &mut ops);
        watcher.tick(t0 + Duration::from_secs(80), &snap(false), &cfg, &mut ops);
        assert_eq!(watcher.phase(), Phase::Waiting);
    }

    #[test]
    fn startup_connected_suspends_by_default_and_manual_launch_activates_only_with_pad() {
        let cfg = Config::default();
        let mut ops = FakeOps::new();
        let mut watcher = Watcher::new();
        let t0 = Instant::now();

        watcher.init_startup(&snap(true), &cfg, &ops);
        assert_eq!(watcher.phase(), Phase::Suspended);

        // Manual launch while pad connected and unpaused enters Active.
        assert_eq!(
            watcher.manual_launch_steam(t0, &mut ops),
            Some(WatcherEvent::Started)
        );
        assert_eq!(watcher.phase(), Phase::Active);

        // Manual launch with no pad connected launches Steam without entering Active.
        let mut watcher2 = Watcher::new();
        assert_eq!(watcher2.manual_launch_steam(t0, &mut ops), None);
        assert_eq!(watcher2.phase(), Phase::Waiting);
        assert_eq!(ops.launches, 2);

        // Manual launch while paused does not enter Active either.
        watcher.set_paused(true);
        let mut watcher3 = Watcher::new();
        watcher3.init_startup(&snap(true), &cfg, &ops);
        watcher3.set_paused(true);
        assert_eq!(watcher3.manual_launch_steam(t0, &mut ops), None);
        assert_eq!(watcher3.phase(), Phase::Suspended);
    }
}
