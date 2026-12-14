//! Dynamic XInput controller & battery polling (`xinput1_4` -> `xinput1_3` -> `xinput9_1_0`).

use serde::{Deserialize, Serialize};

/// Battery state reported by XInput (`XInputGetBatteryInformation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PadBattery {
    /// Connected over USB cable.
    Wired,
    /// Wireless battery full.
    Full,
    /// Wireless battery medium.
    Medium,
    /// Wireless battery low.
    Low,
    /// Wireless battery critically empty.
    Empty,
    /// Connected, but battery query unavailable (`xinput9_1_0` or unsupported pad).
    Unknown,
}

/// Snapshot of a single XInput player slot (`0..=3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PadSlot {
    /// Zero-based player index (`0..=3`, displayed as `P1..P4`).
    pub index: u8,
    /// Whether a gamepad responded to `XInputGetState`.
    pub connected: bool,
    /// Battery state when `connected` is `true`.
    pub battery: Option<PadBattery>,
}

impl PadSlot {
    /// Returns an empty disconnected slot for `index`.
    #[must_use]
    pub const fn disconnected(index: u8) -> Self {
        Self {
            index,
            connected: false,
            battery: None,
        }
    }
}

/// Aggregated XInput poll result across all 4 player slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XInputSnapshot {
    /// Active XInput DLL name (`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`, or `none`).
    pub backend: String,
    /// Status of player slots P1..P4.
    pub slots: [PadSlot; 4],
}

impl XInputSnapshot {
    /// Number of currently connected XInput controllers (`0..=4`).
    #[must_use]
    pub fn connected_count(&self) -> u8 {
        self.slots.iter().filter(|slot| slot.connected).count() as u8
    }

    /// Returns `true` if at least one controller is connected.
    #[must_use]
    pub fn any_connected(&self) -> bool {
        self.connected_count() > 0
    }
}

impl Default for XInputSnapshot {
    fn default() -> Self {
        Self {
            backend: "undetermined".to_owned(),
            slots: [
                PadSlot::disconnected(0),
                PadSlot::disconnected(1),
                PadSlot::disconnected(2),
                PadSlot::disconnected(3),
            ],
        }
    }
}

#[cfg(windows)]
mod native {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::UI::Input::XboxController::{
        BATTERY_DEVTYPE_GAMEPAD, BATTERY_LEVEL_EMPTY, BATTERY_LEVEL_FULL, BATTERY_LEVEL_LOW,
        BATTERY_LEVEL_MEDIUM, BATTERY_TYPE_DISCONNECTED, BATTERY_TYPE_UNKNOWN, BATTERY_TYPE_WIRED,
        XINPUT_BATTERY_INFORMATION, XINPUT_STATE,
    };

    use super::{PadBattery, PadSlot, XInputSnapshot};
    use crate::paths::to_wide_null;

    type FnGetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
    type FnGetBattery = unsafe extern "system" fn(u32, u8, *mut XINPUT_BATTERY_INFORMATION) -> u32;

    /// Dynamically loaded Windows XInput backend.
    pub struct XInputReader {
        module: HMODULE,
        backend_name: &'static str,
        get_state: Option<FnGetState>,
        get_battery: Option<FnGetBattery>,
    }

    // SAFETY: Loaded Windows DLL handle and function pointers are immutable and
    // safe to call across threads (`XInputGetState` is thread-safe).
    unsafe impl Send for XInputReader {}
    unsafe impl Sync for XInputReader {}

    impl XInputReader {
        /// Loads the highest available XInput DLL (`xinput1_4` -> `xinput1_3` -> `xinput9_1_0`).
        #[must_use]
        pub fn new() -> Self {
            const CANDIDATES: [&str; 3] = ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"];

            for name in CANDIDATES {
                let wide = to_wide_null(name);
                // SAFETY: `wide` is a valid null-terminated UTF-16 DLL name.
                let module = unsafe { LoadLibraryW(wide.as_ptr()) };
                if module.is_null() {
                    continue;
                }

                // SAFETY: `module` is non-null; symbol names are null-terminated ASCII.
                let get_state_ptr =
                    unsafe { GetProcAddress(module, c"XInputGetState".as_ptr().cast()) };
                if let Some(proc_fn) = get_state_ptr {
                    // SAFETY: `XInputGetState` ABI matches `FnGetState`.
                    let get_state: FnGetState = unsafe {
                        std::mem::transmute::<*const c_void, FnGetState>(proc_fn as *const c_void)
                    };

                    // `XInputGetBatteryInformation` is optional (absent on `xinput9_1_0.dll`).
                    // SAFETY: `module` is valid.
                    let get_battery = unsafe {
                        GetProcAddress(module, c"XInputGetBatteryInformation".as_ptr().cast()).map(
                            |f| {
                                std::mem::transmute::<*const c_void, FnGetBattery>(
                                    f as *const c_void,
                                )
                            },
                        )
                    };

                    return Self {
                        module,
                        backend_name: name,
                        get_state: Some(get_state),
                        get_battery,
                    };
                }

                // SAFETY: `module` was returned by `LoadLibraryW`.
                unsafe {
                    FreeLibrary(module);
                }
            }

            Self {
                module: std::ptr::null_mut(),
                backend_name: "none",
                get_state: None,
                get_battery: None,
            }
        }

        /// Returns the loaded XInput DLL name (or `"none"`).
        #[must_use]
        pub const fn backend_name(&self) -> &'static str {
            self.backend_name
        }

        /// Polls all 4 XInput player slots (`0..=3`).
        #[must_use]
        pub fn poll(&self) -> XInputSnapshot {
            let mut slots = [
                PadSlot::disconnected(0),
                PadSlot::disconnected(1),
                PadSlot::disconnected(2),
                PadSlot::disconnected(3),
            ];

            let Some(get_state) = self.get_state else {
                return XInputSnapshot {
                    backend: self.backend_name.to_owned(),
                    slots,
                };
            };

            for (idx, slot) in slots.iter_mut().enumerate() {
                // SAFETY: Zeroed `XINPUT_STATE` is valid before calling `XInputGetState`.
                let mut state: XINPUT_STATE = unsafe { std::mem::zeroed() };
                // SAFETY: `get_state` is a valid `XInputGetState` function pointer.
                let rc = unsafe { get_state(idx as u32, &mut state) };
                if rc == 0 {
                    slot.connected = true;
                    slot.battery = Some(self.query_battery(idx as u32));
                }
            }

            XInputSnapshot {
                backend: self.backend_name.to_owned(),
                slots,
            }
        }

        fn query_battery(&self, index: u32) -> PadBattery {
            let Some(get_battery) = self.get_battery else {
                return PadBattery::Unknown;
            };

            // SAFETY: Zeroed `XINPUT_BATTERY_INFORMATION` is valid.
            let mut info: XINPUT_BATTERY_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: `get_battery` is a valid `XInputGetBatteryInformation` function pointer.
            let rc = unsafe { get_battery(index, BATTERY_DEVTYPE_GAMEPAD, &mut info) };
            if rc != 0 {
                return PadBattery::Unknown;
            }

            match info.BatteryType {
                BATTERY_TYPE_WIRED => PadBattery::Wired,
                BATTERY_TYPE_DISCONNECTED | BATTERY_TYPE_UNKNOWN => PadBattery::Unknown,
                _ => match info.BatteryLevel {
                    BATTERY_LEVEL_FULL => PadBattery::Full,
                    BATTERY_LEVEL_MEDIUM => PadBattery::Medium,
                    BATTERY_LEVEL_LOW => PadBattery::Low,
                    BATTERY_LEVEL_EMPTY => PadBattery::Empty,
                    _ => PadBattery::Unknown,
                },
            }
        }
    }

    impl Default for XInputReader {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for XInputReader {
        fn drop(&mut self) {
            if !self.module.is_null() {
                // SAFETY: `self.module` was returned by `LoadLibraryW` and owned by `self`.
                unsafe {
                    FreeLibrary(self.module);
                }
            }
        }
    }
}

#[cfg(windows)]
pub use native::XInputReader;
