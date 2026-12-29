use crate::low_ram;
use crate::state::AppState;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const AFK_CYCLE_SECS: u64 = 600; // 10 minutes
const IDLE_THRESHOLD_MS: u32 = 15_000;

#[cfg(windows)]
fn user_idle_ms() -> u32 {
    use std::mem::size_of;
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii).as_bool() {
            GetTickCount().wrapping_sub(lii.dwTime)
        } else {
            0
        }
    }
}

#[cfg(windows)]
fn send_f13_key() {
    use std::mem::size_of;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };

    let vk_f13 = VIRTUAL_KEY(0x7C);
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk_f13,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk_f13,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    unsafe {
        let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

/// Sends a benign F13 pulse to the given RoLite-tracked Roblox PIDs.
/// When `force` is false, only runs while the user has been idle for `>= 15s`.
pub fn pulse_anti_afk(pids: &[u32], force: bool) -> usize {
    #[cfg(windows)]
    {
        if pids.is_empty() || (!force && user_idle_ms() < IDLE_THRESHOLD_MS) {
            return 0;
        }
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, IsIconic, SetForegroundWindow, ShowWindow, SW_MINIMIZE, SW_RESTORE,
        };

        let prev_fg = unsafe { GetForegroundWindow() };
        let mut pulsed = 0usize;

        for &pid in pids {
            if !force && user_idle_ms() < 500 {
                break;
            }
            if let Some(hwnd) = low_ram::find_window_for_pid(pid) {
                unsafe {
                    let was_min = IsIconic(hwnd).as_bool();
                    if was_min {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(hwnd);
                    std::thread::sleep(Duration::from_millis(60));
                    send_f13_key();
                    std::thread::sleep(Duration::from_millis(40));
                    if was_min {
                        let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    }
                    pulsed += 1;
                }
            }
        }

        unsafe {
            if !prev_fg.0.is_null() {
                let _ = SetForegroundWindow(prev_fg);
            }
        }
        pulsed
    }
    #[cfg(not(windows))]
    {
        let _ = (pids, force);
        0
    }
}

pub fn spawn_anti_afk_daemon(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        let mut remaining = AFK_CYCLE_SECS;

        loop {
            interval.tick().await;
            let state = app.state::<AppState>();
            let enabled = state.anti_afk_enabled.load(Ordering::Relaxed);
            if !enabled {
                remaining = AFK_CYCLE_SECS;
                state.next_afk_pulse_sec.store(0, Ordering::Relaxed);
                continue;
            }

            if remaining > 0 {
                remaining -= 1;
            }
            state.next_afk_pulse_sec.store(remaining, Ordering::Relaxed);

            if remaining == 0 {
                let pids: Vec<u32> = state
                    .instances
                    .lock()
                    .map(|g| g.iter().map(|i| i.pid).collect())
                    .unwrap_or_default();
                let pulsed = tauri::async_runtime::spawn_blocking(move || pulse_anti_afk(&pids, false))
                    .await
                    .unwrap_or(0);
                // Retry sooner (30s) if skipped because user was actively moving the mouse
                remaining = if pulsed > 0 { AFK_CYCLE_SECS } else { 30 };
                state.next_afk_pulse_sec.store(remaining, Ordering::Relaxed);
            }
        }
    });
}
