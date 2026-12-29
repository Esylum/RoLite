use crate::launcher::{self, RunningInstanceInfo};
use crate::login_webview;
use crate::roblox_api;
use crate::state::{AppState, AppStateSnapshot};
use crate::storage::{AccountSummary, GroupInfo, LaunchLogEntry};
use crate::telemetry::{sample_system_telemetry, SystemTelemetry};
use crate::tray;
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCookiesResult {
    pub added: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[tauri::command]
pub fn get_system_telemetry(state: State<'_, AppState>) -> SystemTelemetry {
    sample_system_telemetry(&state.last_cpu_times)
}

#[tauri::command]
pub fn get_app_state(state: State<'_, AppState>) -> AppStateSnapshot {
    state.snapshot()
}

#[tauri::command]
pub async fn enter_sleep_to_tray(app: AppHandle) -> Result<ActionResult, String> {
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let _ = tray::sleep_to_tray(&app_handle);
    });
    Ok(ActionResult {
        ok: true,
        message: "Entered Sleep-to-Tray (WebView2 destroyed)".to_string(),
    })
}

#[tauri::command]
pub fn toggle_anti_afk(state: State<'_, AppState>) -> bool {
    let next = !state.anti_afk_enabled.load(Ordering::Relaxed);
    state.anti_afk_enabled.store(next, Ordering::Relaxed);
    let _ = state
        .storage
        .set_setting("anti_afk_enabled", if next { "true" } else { "false" });
    next
}

#[tauri::command]
pub fn set_close_to_sleep(state: State<'_, AppState>, enabled: bool) -> bool {
    state.close_to_sleep.store(enabled, Ordering::Relaxed);
    let _ = state
        .storage
        .set_setting("close_to_sleep", if enabled { "true" } else { "false" });
    enabled
}

#[tauri::command]
pub fn set_active_preset(state: State<'_, AppState>, preset_id: String) -> Result<String, String> {
    let valid = matches!(
        preset_id.as_str(),
        "ultra-density" | "balanced" | "main-full"
    );
    if !valid {
        return Err(format!("Unknown preset: {preset_id}"));
    }
    let mut guard = state.active_preset.lock().map_err(|e| e.to_string())?;
    *guard = preset_id.clone();
    let _ = state.storage.set_setting("active_preset", &preset_id);
    Ok(preset_id)
}

#[tauri::command]
pub fn trigger_trim_all(state: State<'_, AppState>) -> ActionResult {
    let msg = launcher::trim_all_instances(&state);
    ActionResult {
        ok: true,
        message: msg,
    }
}

#[tauri::command]
pub fn trigger_stop_all(state: State<'_, AppState>) -> ActionResult {
    let msg = launcher::stop_all_instances(&state);
    ActionResult {
        ok: true,
        message: msg,
    }
}

#[tauri::command]
pub fn quit_app(app: AppHandle, state: State<'_, AppState>) {
    state.allow_quit.store(true, Ordering::SeqCst);
    app.exit(0);
}

// ================= VAULT & ACCOUNT COMMANDS =================

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountSummary>, String> {
    state.storage.list_accounts()
}

#[tauri::command]
pub fn list_groups(state: State<'_, AppState>) -> Result<Vec<GroupInfo>, String> {
    state.storage.list_groups()
}

#[tauri::command]
pub fn create_group(
    state: State<'_, AppState>,
    name: String,
    color_hex: String,
) -> Result<GroupInfo, String> {
    state.storage.create_group(&name, &color_hex)
}

#[tauri::command]
pub async fn open_roblox_login(app: AppHandle) -> Result<ActionResult, String> {
    login_webview::open_roblox_login_window(app).await?;
    Ok(ActionResult {
        ok: true,
        message: "Opened Roblox sign-in window.".to_string(),
    })
}

#[tauri::command]
pub async fn import_cookies(
    app: AppHandle,
    state: State<'_, AppState>,
    raw_lines: String,
    group_id: Option<i64>,
) -> Result<ImportCookiesResult, String> {
    let mut added = 0usize;
    let mut failed = 0usize;
    let mut errors = Vec::new();

    for (idx, line) in raw_lines.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Support both raw `.ROBLOSECURITY` and `username:cookie` format
        let cookie = if let Some(pos) = trimmed.find("_|WARNING:") {
            &trimmed[pos..]
        } else if let Some((_, right)) = trimmed.split_once(':') {
            right.trim()
        } else {
            trimmed
        };

        match roblox_api::validate_cookie(&state.http, cookie).await {
            Ok(v) => {
                let final_cookie = v.rotated_cookie.as_deref().unwrap_or(cookie);
                match state.storage.upsert_account(
                    &state.vault,
                    v.roblox_user_id,
                    &v.username,
                    &v.display_name,
                    &v.avatar_url,
                    final_cookie,
                    group_id,
                ) {
                    Ok(_) => added += 1,
                    Err(e) => {
                        failed += 1;
                        errors.push(format!("Line {}: {e}", idx + 1));
                    }
                }
            }
            Err(e) => {
                failed += 1;
                errors.push(format!("Line {}: {e}", idx + 1));
            }
        }
    }

    if added > 0 {
        let _ = app.emit("rolite://accounts-changed", ());
    }

    Ok(ImportCookiesResult {
        added,
        failed,
        errors,
    })
}

#[tauri::command]
pub async fn validate_account_cookie(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: i64,
) -> Result<ActionResult, String> {
    let (rbx_id, cookie) = state.storage.get_account_cookie(&state.vault, account_id)?;
    match roblox_api::validate_cookie(&state.http, &cookie).await {
        Ok(v) => {
            if let Some(rot) = v.rotated_cookie {
                let _ = state
                    .storage
                    .update_account_cookie(&state.vault, account_id, rbx_id, &rot);
            }
            let _ = state.storage.update_cookie_status(
                account_id,
                "valid",
                Some(&v.username),
                Some(&v.display_name),
                Some(&v.avatar_url),
            );
            let _ = app.emit("rolite://accounts-changed", ());
            Ok(ActionResult {
                ok: true,
                message: format!("{} session is valid.", v.username),
            })
        }
        Err(e) => {
            let _ = state
                .storage
                .update_cookie_status(account_id, "expired", None, None, None);
            let _ = app.emit("rolite://accounts-changed", ());
            Ok(ActionResult {
                ok: false,
                message: e.to_string(),
            })
        }
    }
}

#[tauri::command]
pub async fn validate_all_accounts(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let accounts = state.storage.list_accounts()?;
    let mut valid_count = 0usize;
    let mut expired_count = 0usize;

    for acc in accounts {
        if let Ok((rbx_id, cookie)) = state.storage.get_account_cookie(&state.vault, acc.id) {
            match roblox_api::validate_cookie(&state.http, &cookie).await {
                Ok(v) => {
                    if let Some(rot) = v.rotated_cookie {
                        let _ = state
                            .storage
                            .update_account_cookie(&state.vault, acc.id, rbx_id, &rot);
                    }
                    let _ = state.storage.update_cookie_status(
                        acc.id,
                        "valid",
                        Some(&v.username),
                        Some(&v.display_name),
                        Some(&v.avatar_url),
                    );
                    valid_count += 1;
                }
                Err(_) => {
                    let _ = state
                        .storage
                        .update_cookie_status(acc.id, "expired", None, None, None);
                    expired_count += 1;
                }
            }
        }
    }

    let _ = app.emit("rolite://accounts-changed", ());
    Ok(ActionResult {
        ok: true,
        message: format!("Checked sign-ins: {valid_count} valid, {expired_count} expired."),
    })
}

#[tauri::command]
pub fn update_account_meta(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: i64,
    alias: String,
    notes: String,
    group_id: Option<i64>,
) -> Result<AccountSummary, String> {
    let updated = state
        .storage
        .update_account_meta(account_id, &alias, &notes, group_id)?;
    let _ = app.emit("rolite://accounts-changed", ());
    Ok(updated)
}

#[tauri::command]
pub fn set_main_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: i64,
    is_main: bool,
) -> Result<ActionResult, String> {
    state.storage.set_main_account(account_id, is_main)?;
    let _ = app.emit("rolite://accounts-changed", ());
    Ok(ActionResult {
        ok: true,
        message: if is_main {
            "Assigned MAIN account (Full Quality & protected).".to_string()
        } else {
            "Removed MAIN badge.".to_string()
        },
    })
}

#[tauri::command]
pub fn delete_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: i64,
) -> Result<ActionResult, String> {
    state.storage.delete_account(account_id)?;
    let _ = app.emit("rolite://accounts-changed", ());
    Ok(ActionResult {
        ok: true,
        message: "Account removed from vault.".to_string(),
    })
}

// ================= LAUNCH & LIVE INSTANCE COMMANDS =================

#[tauri::command]
pub async fn launch_accounts(
    state: State<'_, AppState>,
    account_ids: Vec<i64>,
    target_raw: String,
) -> Result<ActionResult, String> {
    let msg = launcher::launch_batch(&state, account_ids, target_raw).await?;
    Ok(ActionResult {
        ok: true,
        message: msg,
    })
}

#[tauri::command]
pub fn list_running_instances(state: State<'_, AppState>) -> Vec<RunningInstanceInfo> {
    launcher::sample_running_instances(&state)
}

#[tauri::command]
pub fn list_launch_logs(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<LaunchLogEntry>, String> {
    state.storage.list_launch_logs(limit.unwrap_or(30))
}

#[tauri::command]
pub fn trim_instance(state: State<'_, AppState>, pid: u32) -> Result<ActionResult, String> {
    let msg = launcher::trim_instance(&state, pid)?;
    Ok(ActionResult {
        ok: true,
        message: msg,
    })
}

#[tauri::command]
pub fn focus_instance(pid: u32) -> Result<ActionResult, String> {
    #[cfg(windows)]
    launcher::show_pid_window(pid, false)?;
    Ok(ActionResult {
        ok: true,
        message: format!("Brought PID {pid} to foreground."),
    })
}

#[tauri::command]
pub fn minimize_instance(pid: u32) -> Result<ActionResult, String> {
    #[cfg(windows)]
    launcher::show_pid_window(pid, true)?;
    Ok(ActionResult {
        ok: true,
        message: format!("Minimized PID {pid}."),
    })
}

#[tauri::command]
pub fn kill_instance(state: State<'_, AppState>, pid: u32) -> Result<ActionResult, String> {
    let msg = launcher::kill_instance(&state, pid)?;
    Ok(ActionResult {
        ok: true,
        message: msg,
    })
}

#[tauri::command]
pub fn reset_multi_instance(state: State<'_, AppState>) -> Result<ActionResult, String> {
    let msg = launcher::reset_multi_instance(&state)?;
    Ok(ActionResult {
        ok: true,
        message: msg,
    })
}

#[tauri::command]
pub fn tile_tiny_windows(state: State<'_, AppState>) -> ActionResult {
    let pids: Vec<u32> = state
        .instances
        .lock()
        .map(|g| g.iter().filter(|i| !i.is_main).map(|i| i.pid).collect())
        .unwrap_or_default();
    #[cfg(windows)]
    let count = crate::low_ram::tile_windows_tiny(&pids);
    #[cfg(not(windows))]
    let count = 0usize;
    ActionResult {
        ok: true,
        message: format!("Tiled {count} alt window(s) into a compact 260×180 grid."),
    }
}

#[tauri::command]
pub fn set_ram_press_mb(state: State<'_, AppState>, cap_mb: u32) -> ActionResult {
    let normalized = if cap_mb == 0 {
        0
    } else {
        cap_mb.clamp(40, 2048)
    };
    state.ram_press_mb.store(normalized, Ordering::Relaxed);
    let _ = state
        .storage
        .set_setting("ram_press_mb", &normalized.to_string());

    #[cfg(windows)]
    {
        let alt_pids: Vec<u32> = state
            .instances
            .lock()
            .map(|g| g.iter().filter(|i| !i.is_main).map(|i| i.pid).collect())
            .unwrap_or_default();
        if normalized == 0 {
            for pid in alt_pids {
                crate::low_ram::clear_ram_press(pid);
            }
        } else {
            for pid in alt_pids {
                let _ = crate::low_ram::apply_low_ram_tier(pid, None);
                if let Ok((before, after)) = crate::low_ram::press_process_ram(pid, normalized) {
                    if let Ok(mut guard) = state.instances.lock() {
                        if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                            if before > inst.peak_ws_mb {
                                inst.peak_ws_mb = before;
                            }
                            inst.eco_qos = true;
                            inst.recently_trimmed = true;
                            crate::low_ram::set_window_title(
                                pid,
                                &format!("@{} — {after:.0} MB · RoLite", inst.username),
                            );
                        }
                    }
                }
            }
        }
    }

    ActionResult {
        ok: true,
        message: if normalized == 0 {
            "Hard RAM Press turned OFF (released Working-Set caps).".to_string()
        } else {
            format!("Hard RAM Press set to {normalized} MB cap per alt.")
        },
    }
}

#[tauri::command]
pub fn tile_windows_grid(state: State<'_, AppState>, cols: usize, rows: usize) -> ActionResult {
    let pids: Vec<u32> = state
        .instances
        .lock()
        .map(|g| g.iter().filter(|i| !i.is_main).map(|i| i.pid).collect())
        .unwrap_or_default();
    let count = crate::low_ram::tile_windows_grid(&pids, cols, rows);
    ActionResult {
        ok: true,
        message: format!("Tiled {count} RoLite alt window(s) into {cols}×{rows} grid."),
    }
}

#[tauri::command]
pub fn restore_all_windows(state: State<'_, AppState>) -> ActionResult {
    let pids: Vec<u32> = state
        .instances
        .lock()
        .map(|g| g.iter().map(|i| i.pid).collect())
        .unwrap_or_default();
    let count = crate::low_ram::restore_all_windows(&pids);
    ActionResult {
        ok: true,
        message: format!("Restored {count} RoLite window(s)."),
    }
}

#[tauri::command]
pub async fn open_account_browser(
    app: AppHandle,
    account_id: i64,
) -> Result<ActionResult, String> {
    let msg = crate::browser_profile::open_account_browser(app, account_id).await?;
    Ok(ActionResult {
        ok: true,
        message: msg,
    })
}

#[tauri::command]
pub fn close_all_browser_profiles(app: AppHandle) -> ActionResult {
    let count = crate::browser_profile::close_all_browser_profiles(&app);
    ActionResult {
        ok: true,
        message: format!("Closed {count} web profile window(s) — browser RAM released to 0 MB."),
    }
}

#[tauri::command]
pub async fn run_anti_afk_now(state: State<'_, AppState>) -> Result<ActionResult, String> {
    let pids: Vec<u32> = state
        .instances
        .lock()
        .map(|g| g.iter().map(|i| i.pid).collect())
        .unwrap_or_default();
    let pulsed =
        tauri::async_runtime::spawn_blocking(move || crate::anti_afk::pulse_anti_afk(&pids, true))
            .await
            .unwrap_or(0);
    Ok(ActionResult {
        ok: true,
        message: format!("Sent benign F13 Anti-AFK pulse to {pulsed} RoLite window(s)."),
    })
}
