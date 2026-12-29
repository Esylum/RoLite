use crate::low_ram::{self, JobHandle};
use crate::roblox_api;
use crate::state::AppState;
use crate::telemetry::sample_system_telemetry;
use rand::Rng;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchTarget {
    /// Launch directly into Roblox Desktop App Home (no link required!)
    AppHome,
    Place {
        place_id: i64,
    },
    PrivateServer {
        place_id: i64,
        link_code: String,
    },
}

#[derive(Clone)]
pub struct TrackedInstance {
    pub pid: u32,
    pub account_id: i64,
    pub username: String,
    pub display_name: String,
    pub is_main: bool,
    pub launch_mode: String,
    pub target_label: String,
    pub started_at_ms: i64,
    pub recently_trimmed: bool,
    pub eco_qos: bool,
    pub cpu_cap_pct: Option<u8>,
    pub peak_ws_mb: f32,
    pub _job_handle: Option<Arc<JobHandle>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningInstanceInfo {
    pub pid: u32,
    pub account_id: i64,
    pub username: String,
    pub display_name: String,
    pub is_main: bool,
    pub launch_mode: String,
    pub target_label: String,
    pub uptime_sec: u64,
    pub ws_mb: f32,
    pub peak_ws_mb: f32,
    pub saved_pct: u32,
    pub commit_mb: f32,
    pub recently_trimmed: bool,
    pub eco_qos: bool,
    pub cpu_cap_pct: Option<u8>,
}

/// Holds both `ROBLOX_singletonEvent` and `ROBLOX_singletonMutex` (unowned) so multiple
/// `RobloxPlayerBeta.exe` processes run independently side-by-side, and dynamically
/// locks Roblox's shared desktop credential files while RoLite clients run.
pub struct MultiGuard {
    #[cfg(windows)]
    mutex_handle: Mutex<Option<isize>>,
    #[cfg(windows)]
    secondary_mutex: Mutex<Option<isize>>,
    #[cfg(windows)]
    shared_locks: Mutex<Vec<std::fs::File>>,
}

impl MultiGuard {
    pub fn acquire() -> Self {
        let guard = Self {
            #[cfg(windows)]
            mutex_handle: Mutex::new(None),
            #[cfg(windows)]
            secondary_mutex: Mutex::new(None),
            #[cfg(windows)]
            shared_locks: Mutex::new(Vec::new()),
        };
        guard.try_acquire();
        guard
    }

    pub fn is_active(&self) -> bool {
        #[cfg(windows)]
        {
            self.mutex_handle
                .lock()
                .map(|g| g.is_some())
                .unwrap_or(false)
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    /// Attempts to create `ROBLOX_singletonEvent` and `ROBLOX_singletonMutex` (unowned `false`).
    pub fn try_acquire(&self) -> bool {
        #[cfg(windows)]
        {
            use windows::core::w;
            use windows::Win32::System::Threading::CreateMutexW;

            let ok_primary = if let Ok(mut slot) = self.mutex_handle.lock() {
                if slot.is_some() {
                    true
                } else if let Ok(h) =
                    unsafe { CreateMutexW(None, false, w!("ROBLOX_singletonEvent")) }
                {
                    *slot = Some(h.0 as isize);
                    true
                } else {
                    false
                }
            } else {
                false
            };

            if let Ok(mut slot2) = self.secondary_mutex.lock() {
                if slot2.is_none() {
                    if let Ok(h2) =
                        unsafe { CreateMutexW(None, false, w!("ROBLOX_singletonMutex")) }
                    {
                        *slot2 = Some(h2.0 as isize);
                    }
                }
            }

            ok_primary
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    /// Backs up and exclusively locks `RobloxCookies.dat` and `appStorage.json` while RoLite clients run.
    pub fn backup_and_lock_shared_login_files(&self, data_dir: &std::path::Path) {
        #[cfg(windows)]
        {
            if let Ok(mut guard) = self.shared_locks.lock() {
                if !guard.is_empty() {
                    return;
                }
                backup_og_roblox_files(data_dir);
                *guard = lock_shared_roblox_files();
            }
        }
        #[cfg(not(windows))]
        {
            let _ = data_dir;
        }
    }

    /// Releases shared login locks and restores original `RobloxCookies.dat` & `appStorage.json`
    /// ONLY when 0 tracked instances AND 0 RobloxPlayerBeta.exe processes remain alive.
    pub fn release_and_restore_shared_login_files(&self, data_dir: &std::path::Path) {
        #[cfg(windows)]
        {
            if let Ok(mut guard) = self.shared_locks.lock() {
                guard.clear();
            }
            recover_og_roblox_backup(data_dir);
        }
        #[cfg(not(windows))]
        {
            let _ = data_dir;
        }
    }
}

#[cfg(windows)]
fn og_backup_dir(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("og_roblox_backup")
}

#[cfg(windows)]
fn roblox_local_storage_dir() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    Some(
        PathBuf::from(local_app_data)
            .join("Roblox")
            .join("LocalStorage"),
    )
}

#[cfg(windows)]
fn backup_og_roblox_files(data_dir: &std::path::Path) {
    let Some(ls_dir) = roblox_local_storage_dir() else {
        return;
    };
    let bak_dir = og_backup_dir(data_dir);
    let _ = std::fs::create_dir_all(&bak_dir);
    for filename in ["RobloxCookies.dat", "appStorage.json"] {
        let src = ls_dir.join(filename);
        let dst = bak_dir.join(filename);
        // Only snapshot if no un-restored backup exists (prevents overwriting OG with alt!)
        if src.exists() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

#[cfg(windows)]
pub fn recover_og_roblox_backup(data_dir: &std::path::Path) {
    let Some(ls_dir) = roblox_local_storage_dir() else {
        return;
    };
    let bak_dir = og_backup_dir(data_dir);
    if !bak_dir.exists() {
        return;
    }
    for filename in ["RobloxCookies.dat", "appStorage.json"] {
        let bak = bak_dir.join(filename);
        let target = ls_dir.join(filename);
        if bak.exists() {
            if let Ok(bytes) = std::fs::read(&bak) {
                if std::fs::write(&target, &bytes).is_ok() {
                    let _ = std::fs::remove_file(&bak);
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub fn recover_og_roblox_backup(_data_dir: &std::path::Path) {}

#[cfg(windows)]
fn lock_shared_roblox_files() -> Vec<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Foundation::GENERIC_READ;

    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return Vec::new();
    };
    let dir = PathBuf::from(local_app_data)
        .join("Roblox")
        .join("LocalStorage");
    let _ = std::fs::create_dir_all(&dir);

    let mut locked = Vec::new();
    for filename in ["RobloxCookies.dat", "appStorage.json"] {
        let path = dir.join(filename);
        if let Ok(file) = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .access_mode(GENERIC_READ.0)
            .share_mode(0)
            .open(&path)
        {
            locked.push(file);
        }
    }
    locked
}

pub fn reset_multi_instance(state: &AppState) -> Result<String, String> {
    #[cfg(windows)]
    let killed = low_ram::kill_all_roblox_processes();
    #[cfg(not(windows))]
    let killed = 0usize;

    if let Ok(mut guard) = state.instances.lock() {
        guard.clear();
    }
    state
        .multi_guard
        .release_and_restore_shared_login_files(&state.data_dir);

    std::thread::sleep(Duration::from_millis(450));
    #[cfg(windows)]
    sweep_ghost_tray_icons();

    if state.multi_guard.try_acquire() {
        Ok(format!(
            "Closed {killed} existing Roblox process(es) and activated Multi-Instance isolation!"
        ))
    } else {
        Err("Another program (possibly running as Administrator) still holds ROBLOX_singletonEvent. Close all Roblox windows or bootstrappers and try again.".to_string())
    }
}

pub fn parse_launch_target(raw: &str) -> Result<LaunchTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(LaunchTarget::AppHome);
    }

    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        let place_id = trimmed
            .parse::<i64>()
            .map_err(|_| "Invalid Place ID".to_string())?;
        if place_id > 0 {
            return Ok(LaunchTarget::Place { place_id });
        }
    }

    if trimmed.to_ascii_lowercase().starts_with("roblox://") {
        if let Ok(u) = Url::parse(trimmed) {
            let pairs: HashMap<_, _> = u.query_pairs().into_owned().collect();
            if let Some(pid_str) = pairs.get("placeId").or_else(|| pairs.get("placeid")) {
                if let Ok(place_id) = pid_str.parse::<i64>() {
                    if let Some(code) = pairs.get("linkCode") {
                        return Ok(LaunchTarget::PrivateServer {
                            place_id,
                            link_code: code.clone(),
                        });
                    }
                    return Ok(LaunchTarget::Place { place_id });
                }
            }
        }
    }

    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    if let Ok(u) = Url::parse(&with_scheme) {
        let segments: Vec<&str> = u.path_segments().map(|s| s.collect()).unwrap_or_default();
        if let Some(idx) = segments.iter().position(|s| s.eq_ignore_ascii_case("games")) {
            if let Some(id_seg) = segments.get(idx + 1) {
                if let Ok(place_id) = id_seg.parse::<i64>() {
                    let pairs: HashMap<_, _> = u.query_pairs().into_owned().collect();
                    if let Some(code) = pairs
                        .get("privateServerLinkCode")
                        .or_else(|| pairs.get("linkCode"))
                    {
                        if !code.is_empty() {
                            return Ok(LaunchTarget::PrivateServer {
                                place_id,
                                link_code: code.clone(),
                            });
                        }
                    }
                    return Ok(LaunchTarget::Place { place_id });
                }
            }
        }
    }

    Err("Could not parse target. Leave blank for Roblox Home, or paste a Place ID / roblox.com/games/... URL.".to_string())
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn build_player_uri(
    ticket: &str,
    launch_time_ms: i64,
    tracker_id: u64,
    target: &LaunchTarget,
) -> String {
    let place_url = match target {
        LaunchTarget::AppHome => None,
        LaunchTarget::Place { place_id } => Some(format!(
            "https://assetgame.roblox.com/Game/PlaceLauncher.ashx?request=RequestGame&browserTrackerId={tracker_id}&placeId={place_id}&isPlayTogetherGame=false"
        )),
        LaunchTarget::PrivateServer {
            place_id,
            link_code,
        } => Some(format!(
            "https://assetgame.roblox.com/Game/PlaceLauncher.ashx?request=RequestPrivateGame&browserTrackerId={tracker_id}&placeId={place_id}&linkCode={}",
            percent_encode(link_code)
        )),
    };

    let mode = if place_url.is_some() { "play" } else { "app" };
    let mut uri = format!(
        "roblox-player:1+launchmode:{mode}+gameinfo:{}+launchtime:{launch_time_ms}",
        percent_encode(ticket)
    );
    if let Some(pu) = place_url {
        uri.push_str("+placelauncherurl:");
        uri.push_str(&percent_encode(&pu));
    }
    uri.push_str(&format!(
        "+browsertrackerid:{tracker_id}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp"
    ));
    uri
}

#[cfg(windows)]
pub fn find_roblox_player_exe() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\ROBLOX Corporation\Environments\roblox-player") {
        if let Ok(exe_str) = key.get_value::<String, _>("clientExe") {
            let p = PathBuf::from(exe_str.trim().trim_matches('"'));
            if p.exists() {
                return Some(p);
            }
        }
    }

    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let versions_dir = PathBuf::from(local).join("Roblox").join("Versions");
        if let Ok(entries) = std::fs::read_dir(versions_dir) {
            let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
            for entry in entries.flatten() {
                let exe = entry.path().join("RobloxPlayerBeta.exe");
                if exe.exists() {
                    if let Ok(meta) = exe.metadata() {
                        let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                        candidates.push((mtime, exe));
                    }
                }
            }
            candidates.sort_by(|a, b| b.0.cmp(&a.0));
            if let Some((_, best)) = candidates.into_iter().next() {
                return Some(best);
            }
        }
    }

    None
}

pub async fn launch_batch(
    state: &AppState,
    account_ids: Vec<i64>,
    target_raw: String,
) -> Result<String, String> {
    if account_ids.is_empty() {
        return Err("Select at least one account to launch.".to_string());
    }

    // Ensure multi-instance singleton mutex is actually held before launching!
    if !state.multi_guard.is_active() && !state.multi_guard.try_acquire() {
        return Err("Roblox was already running before RoLite started, so multi-instance is blocked. Click 'Close Existing Roblox & Activate Multi-Instance' in the amber banner above, then launch again.".to_string());
    }

    let target = parse_launch_target(&target_raw)?;
    let (launch_mode, target_label, place_id) = match &target {
        LaunchTarget::AppHome => ("app".to_string(), "Roblox Home (App)".to_string(), None),
        LaunchTarget::Place { place_id } => (
            "play".to_string(),
            format!("Place #{place_id}"),
            Some(*place_id),
        ),
        LaunchTarget::PrivateServer { place_id, .. } => (
            "play".to_string(),
            format!("Private #{place_id}"),
            Some(*place_id),
        ),
    };

    #[cfg(windows)]
    let exe_path = find_roblox_player_exe().ok_or_else(|| {
        "RobloxPlayerBeta.exe not found. Please install Roblox first.".to_string()
    })?;
    #[cfg(windows)]
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| "Invalid Roblox executable folder.".to_string())?
        .to_path_buf();

    // Back up and exclusively lock original Roblox desktop credentials before spawning any client
    state
        .multi_guard
        .backup_and_lock_shared_login_files(&state.data_dir);

    let mut launched_count = 0usize;
    let mut errors: Vec<String> = Vec::new();
    let total = account_ids.len();
    #[cfg(windows)]
    let mut prepared_alt_runtime: Option<PathBuf> = None;
    #[cfg(windows)]
    let mut alt_runtime_warned = false;

    for (idx, account_id) in account_ids.into_iter().enumerate() {
        if idx > 0 {
            let snap = sample_system_telemetry(&state.last_cpu_times);
            if snap.avail_phys_mb < 1200 {
                let _ = trim_all_instances(state);
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }

        let summary = match state.storage.get_account_summary(account_id) {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("Account #{account_id}: {e}"));
                continue;
            }
        };

        let (rbx_id, cookie) = match state.storage.get_account_cookie(&state.vault, account_id) {
            Ok(pair) => pair,
            Err(e) => {
                errors.push(format!("{}: {e}", summary.username));
                continue;
            }
        };

        let (ticket, rotated) = match roblox_api::fetch_auth_ticket(&state.http, &cookie).await {
            Ok(t) => t,
            Err(e) => {
                let _ = state
                    .storage
                    .update_cookie_status(account_id, "expired", None, None, None);
                let _ = state.storage.record_launch_log(
                    account_id,
                    &summary.username,
                    &launch_mode,
                    &target_raw,
                    place_id,
                    None,
                    "failed",
                );
                errors.push(format!("{}: {e}", summary.username));
                continue;
            }
        };

        if let Some(new_cookie) = rotated {
            let _ = state
                .storage
                .update_account_cookie(&state.vault, account_id, rbx_id, &new_cookie);
        }

        let preset = state
            .active_preset
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "ultra-density".to_string());
        let apply_low_ram = !summary.is_main && preset != "main-full";
        let cpu_cap: Option<u8> = if !apply_low_ram {
            None
        } else if preset == "ultra-density" {
            Some(20)
        } else {
            Some(35)
        };

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let tracker_id: u64 = rand::thread_rng().gen_range(100_000_000_000..999_999_999_999);
        let uri = build_player_uri(&ticket, now_ms, tracker_id, &target);

        // Mirror OG Roblox once per batch into D:\RoLite\data\roblox_runtime\<version>\
        // for non-MAIN alts so OG Roblox configs and ClientSettings are never modified.
        #[cfg(windows)]
        let (spawn_exe, spawn_dir) = if apply_low_ram {
            if prepared_alt_runtime.is_none() {
                let data_dir_clone = state.data_dir.clone();
                let og_exe_clone = exe_path.clone();
                let potato = preset == "ultra-density";
                let prep_res = tokio::task::spawn_blocking(move || {
                    low_ram::prepare_isolated_alt_runtime(&data_dir_clone, &og_exe_clone, potato)
                })
                .await
                .map_err(|e| format!("runtime prep task failed: {e}"))
                .and_then(|r| r);

                match prep_res {
                    Ok(alt_exe) => prepared_alt_runtime = Some(alt_exe),
                    Err(e) => {
                        if !alt_runtime_warned {
                            alt_runtime_warned = true;
                            errors.push(format!(
                                "Isolated D: runtime prep failed ({e}); launching OG exe with zero config changes"
                            ));
                        }
                    }
                }
            }
            if let Some(ref alt_exe) = prepared_alt_runtime {
                let alt_dir = alt_exe.parent().unwrap_or(&exe_dir).to_path_buf();
                (alt_exe.clone(), alt_dir)
            } else {
                (exe_path.clone(), exe_dir.clone())
            }
        } else {
            (exe_path.clone(), exe_dir.clone())
        };

        #[cfg(windows)]
        let spawn_res = {
            use std::os::windows::process::CommandExt;
            let mut cmd = Command::new(&spawn_exe);
            cmd.raw_arg(&uri)
                .current_dir(&spawn_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        };

        match spawn_res {
            Ok(child) => {
                let pid = child.id();

                // Let Roblox boot at 100% CPU & full RAM so its window opens visibly in ~3-5s;
                // low-RAM tier, Job Object CPU cap & hard Working-Set press attach AFTER window appears.
                if let Ok(mut guard) = state.instances.lock() {
                    guard.push(TrackedInstance {
                        pid,
                        account_id,
                        username: summary.username.clone(),
                        display_name: summary.display_name.clone(),
                        is_main: summary.is_main,
                        launch_mode: launch_mode.clone(),
                        target_label: target_label.clone(),
                        started_at_ms: now_ms,
                        recently_trimmed: false,
                        eco_qos: false,
                        cpu_cap_pct: None,
                        peak_ws_mb: 0.0,
                        _job_handle: None,
                    });
                }

                let _ = state.storage.record_launch_log(
                    account_id,
                    &summary.username,
                    &launch_mode,
                    &target_raw,
                    place_id,
                    Some(pid),
                    "launched",
                );

                // Stagger batch launches by 4s to avoid CPU spikes
                if idx + 1 < total {
                    tokio::time::sleep(Duration::from_secs(4)).await;
                }

                // Post-boot task: wait until Roblox's main window is visible + 6s settle,
                // keep window visible (never auto-minimize unexpectedly), then engage RAM Press & CPU cap.
                if apply_low_ram {
                    let cap_mb = state
                        .ram_press_mb
                        .load(std::sync::atomic::Ordering::Relaxed);
                    let username_for_title = summary.username.clone();
                    let instances_arc = state.instances.clone();
                    tokio::spawn(async move {
                        // Poll up to 25s until the Roblox main window actually appears
                        #[cfg(windows)]
                        {
                            for _ in 0..50 {
                                if low_ram::find_window_for_pid(pid).is_some() {
                                    break;
                                }
                                tokio::time::sleep(Duration::from_millis(500)).await;
                            }
                        }
                        // Give LuaApp / game UI 6s to finish rendering cleanly at full speed
                        tokio::time::sleep(Duration::from_secs(6)).await;

                        #[cfg(windows)]
                        {
                            let job_handle = low_ram::apply_low_ram_tier(pid, cpu_cap);
                            let ws_after = if cap_mb > 0 {
                                low_ram::press_process_ram(pid, cap_mb).map(|m| m.1).ok()
                            } else {
                                trim_pid(pid).map(|m| m.1).ok()
                            };
                            if let Ok(mut guard) = instances_arc.lock() {
                                if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                                    inst.eco_qos = true;
                                    inst.cpu_cap_pct = cpu_cap;
                                    inst._job_handle = job_handle;
                                    inst.recently_trimmed = true;
                                }
                            }
                            if let Some(w) = ws_after {
                                low_ram::set_window_title(
                                    pid,
                                    &format!("@{username_for_title} — {w:.0} MB · RoLite"),
                                );
                            }
                        }
                    });
                }

                launched_count += 1;
            }
            Err(e) => {
                errors.push(format!("{}: spawn failed ({e})", summary.username));
            }
        }
    }

    if launched_count == 0 && !errors.is_empty() {
        return Err(errors.join(" | "));
    }

    if errors.is_empty() {
        Ok(format!(
            "Launched {launched_count}/{total} account(s) into {target_label}."
        ))
    } else {
        Ok(format!(
            "Launched {launched_count}/{total}. Warnings: {}",
            errors.join("; ")
        ))
    }
}

#[cfg(windows)]
pub fn query_pid_memory(pid: u32) -> Option<(f32, f32)> {
    use std::mem::size_of;
    use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut exit_code: u32 = 0;
        let alive = GetExitCodeProcess(handle, &mut exit_code).is_ok()
            && exit_code == STILL_ACTIVE.0 as u32;
        if !alive {
            let _ = CloseHandle(handle);
            return None;
        }
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX::default();
        let cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ptr = &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS;
        let mem = if GetProcessMemoryInfo(handle, ptr, cb).is_ok() {
            let ws = ((pmc.WorkingSetSize as f32 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
            let com = ((pmc.PrivateUsage as f32 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
            Some((ws, com))
        } else {
            Some((0.0, 0.0))
        };
        let _ = CloseHandle(handle);
        mem
    }
}

pub fn sample_running_instances(state: &AppState) -> Vec<RunningInstanceInfo> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    let Ok(mut guard) = state.instances.lock() else {
        return Vec::new();
    };

    let mut alive_list = Vec::new();
    let mut out = Vec::new();

    for mut inst in guard.drain(..) {
        #[cfg(windows)]
        let mem_opt = query_pid_memory(inst.pid);
        #[cfg(not(windows))]
        let mem_opt = Some((0.0, 0.0));

        if let Some((ws_mb, commit_mb)) = mem_opt {
            if ws_mb > inst.peak_ws_mb {
                inst.peak_ws_mb = ws_mb;
            }
            let saved_pct = if inst.peak_ws_mb > ws_mb && inst.peak_ws_mb > 1.0 {
                (((inst.peak_ws_mb - ws_mb) / inst.peak_ws_mb) * 100.0)
                    .round()
                    .clamp(0.0, 99.0) as u32
            } else {
                0
            };
            let uptime_sec = now_ms.saturating_sub(inst.started_at_ms).max(0) as u64 / 1000;
            out.push(RunningInstanceInfo {
                pid: inst.pid,
                account_id: inst.account_id,
                username: inst.username.clone(),
                display_name: inst.display_name.clone(),
                is_main: inst.is_main,
                launch_mode: inst.launch_mode.clone(),
                target_label: inst.target_label.clone(),
                uptime_sec,
                ws_mb,
                peak_ws_mb: inst.peak_ws_mb,
                saved_pct,
                commit_mb,
                recently_trimmed: inst.recently_trimmed,
                eco_qos: inst.eco_qos,
                cpu_cap_pct: inst.cpu_cap_pct,
            });
            alive_list.push(inst);
        }
    }

    let is_empty = alive_list.is_empty();
    *guard = alive_list;
    drop(guard);
    if is_empty {
        #[cfg(windows)]
        let any_rbx_left = !low_ram::enumerate_roblox_pids(false).is_empty();
        #[cfg(not(windows))]
        let any_rbx_left = false;
        if !any_rbx_left {
            state
                .multi_guard
                .release_and_restore_shared_login_files(&state.data_dir);
        }
    }
    out
}

#[cfg(windows)]
pub fn trim_pid(pid: u32) -> Result<(f32, f32), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    let before = query_pid_memory(pid).map(|m| m.0).unwrap_or(0.0);
    unsafe {
        let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|e| format!("OpenProcess trim failed: {e}"))?;
        let res = EmptyWorkingSet(handle);
        let _ = CloseHandle(handle);
        res.map_err(|e| format!("EmptyWorkingSet failed: {e}"))?;
    }
    let after = query_pid_memory(pid).map(|m| m.0).unwrap_or(0.0);
    Ok((before, after))
}

pub fn trim_instance(state: &AppState, pid: u32) -> Result<String, String> {
    #[cfg(windows)]
    {
        let cap_mb = state
            .ram_press_mb
            .load(std::sync::atomic::Ordering::Relaxed);
        let (before, after) = if cap_mb > 0 {
            low_ram::press_process_ram(pid, cap_mb)?
        } else {
            trim_pid(pid)?
        };
        if let Ok(mut guard) = state.instances.lock() {
            if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                if before > inst.peak_ws_mb {
                    inst.peak_ws_mb = before;
                }
                inst.recently_trimmed = true;
                low_ram::set_window_title(pid, &format!("@{} — {after:.0} MB · RoLite", inst.username));
            }
        }
        let saved = if before > after && before > 1.0 {
            format!(" (-{:.0}%)", ((before - after) / before) * 100.0)
        } else {
            String::new()
        };
        Ok(format!(
            "Pressed PID {pid}: {before:.0} MB → {after:.0} MB WS{saved}."
        ))
    }
    #[cfg(not(windows))]
    {
        let _ = (state, pid);
        Ok("Trimmed.".to_string())
    }
}

pub fn trim_all_instances(state: &AppState) -> String {
    let mut trimmed_clients = 0usize;
    let mut saved_mb = 0.0f32;
    let cap_mb = state
        .ram_press_mb
        .load(std::sync::atomic::Ordering::Relaxed);

    #[cfg(windows)]
    {
        // Only trim/compress non-MAIN RoLite-tracked instances — never touch external OG Roblox.
        let alt_pids: Vec<u32> = state
            .instances
            .lock()
            .map(|g| g.iter().filter(|i| !i.is_main).map(|i| i.pid).collect())
            .unwrap_or_default();

        for pid in alt_pids {
            let _ = low_ram::apply_low_ram_tier(pid, None);
            let res = if cap_mb > 0 {
                low_ram::press_process_ram(pid, cap_mb)
            } else {
                trim_pid(pid)
            };
            if let Ok((before, after)) = res {
                saved_mb += (before - after).max(0.0);
                trimmed_clients += 1;
                if let Ok(mut guard) = state.instances.lock() {
                    if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                        if before > inst.peak_ws_mb {
                            inst.peak_ws_mb = before;
                        }
                        inst.recently_trimmed = true;
                        low_ram::set_window_title(
                            pid,
                            &format!("@{} — {after:.0} MB · RoLite", inst.username),
                        );
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    let self_res = crate::telemetry::trim_self_working_set();
    #[cfg(not(windows))]
    let self_res: Result<(f32, f32), String> = Ok((0.0, 0.0));

    if trimmed_clients > 0 {
        format!(
            "Trimmed {trimmed_clients} Roblox client(s), freeing ~{saved_mb:.0} MB Working Set."
        )
    } else if let Ok((b, a)) = self_res {
        format!("Trimmed RoLite backend ({b:.1} MB → {a:.1} MB WS). No running clients.")
    } else {
        "Trim All complete.".to_string()
    }
}

#[cfg(windows)]
pub fn show_pid_window(pid: u32, minimize: bool) -> Result<(), String> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, ShowWindow,
        SW_MINIMIZE, SW_RESTORE,
    };

    struct Ctx {
        target_pid: u32,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        let mut win_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        if win_pid == ctx.target_pid && IsWindowVisible(hwnd).as_bool() {
            ctx.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        target_pid: pid,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut Ctx as isize));
        if let Some(hwnd) = ctx.found {
            if minimize {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            } else {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
            Ok(())
        } else {
            Err("Roblox window not found (still booting or hidden).".to_string())
        }
    }
}

#[cfg(windows)]
pub fn kill_pid(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, STILL_ACTIVE, WPARAM};
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_TERMINATE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    // 1. Send WM_CLOSE to ALL windows (including hidden tray message windows) so Roblox
    //    exits cleanly and unregisters its own system tray icon naturally.
    struct CloseCtx {
        target_pid: u32,
    }
    unsafe extern "system" fn close_enum(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam.0 as *const CloseCtx);
        let mut win_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        if win_pid == ctx.target_pid {
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        BOOL(1)
    }

    let ctx = CloseCtx { target_pid: pid };
    unsafe {
        let _ = EnumWindows(Some(close_enum), LPARAM(&ctx as *const CloseCtx as isize));
    }

    // 2. Wait up to 1.2s for graceful shutdown before forcing TerminateProcess
    let mut exited = false;
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(100));
        unsafe {
            match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(h) => {
                    let mut code: u32 = 0;
                    let still_running =
                        GetExitCodeProcess(h, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
                    let _ = CloseHandle(h);
                    if !still_running {
                        exited = true;
                        break;
                    }
                }
                Err(_) => {
                    exited = true;
                    break;
                }
            }
        }
    }

    if !exited {
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, false, pid)
                .map_err(|e| format!("OpenProcess: {e}"))?;
            let res = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
            res.map_err(|e| format!("TerminateProcess: {e}"))?;
        }
    }

    sweep_ghost_tray_icons();
    Ok(())
}

/// Refreshes Windows notification area toolbars via synthetic `WM_MOUSEMOVE` messages
/// (never moves the real cursor) so stale tray icons left by terminated apps vanish instantly.
#[cfg(windows)]
pub fn sweep_ghost_tray_icons() {
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, GetClientRect, PostMessageW, WM_MOUSEMOVE,
    };

    unsafe {
        let sweep_toolbar = |hwnd: HWND| {
            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_ok() {
                let mut y = 4;
                while y < rect.bottom {
                    let mut x = 4;
                    while x < rect.right {
                        let lp = ((y & 0xFFFF) << 16) | (x & 0xFFFF);
                        let _ = PostMessageW(hwnd, WM_MOUSEMOVE, WPARAM(0), LPARAM(lp as isize));
                        x += 12;
                    }
                    y += 12;
                }
            }
        };

        if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if let Ok(notify) = FindWindowExW(tray, HWND::default(), w!("TrayNotifyWnd"), None) {
                if let Ok(pager) =
                    FindWindowExW(notify, HWND::default(), w!("SysPager"), None)
                {
                    if let Ok(tb) =
                        FindWindowExW(pager, HWND::default(), w!("ToolbarWindow32"), None)
                    {
                        sweep_toolbar(tb);
                    }
                }
                if let Ok(tb) =
                    FindWindowExW(notify, HWND::default(), w!("ToolbarWindow32"), None)
                {
                    sweep_toolbar(tb);
                }
            }
        }

        if let Ok(overflow) = FindWindowW(w!("NotifyIconOverflowWindow"), None) {
            if let Ok(tb) =
                FindWindowExW(overflow, HWND::default(), w!("ToolbarWindow32"), None)
            {
                sweep_toolbar(tb);
            }
        }
    }
}

pub fn kill_instance(state: &AppState, pid: u32) -> Result<String, String> {
    #[cfg(windows)]
    let _ = kill_pid(pid);
    let mut is_empty = false;
    if let Ok(mut guard) = state.instances.lock() {
        guard.retain(|i| i.pid != pid);
        is_empty = guard.is_empty();
    }
    if is_empty {
        #[cfg(windows)]
        let any_rbx_left = !low_ram::enumerate_roblox_pids(false).is_empty();
        #[cfg(not(windows))]
        let any_rbx_left = false;
        if !any_rbx_left {
            state
                .multi_guard
                .release_and_restore_shared_login_files(&state.data_dir);
        }
    }
    Ok(format!("Closed Roblox instance (PID {pid})."))
}

pub fn stop_all_instances(state: &AppState) -> String {
    let mut count = 0usize;
    if let Ok(mut guard) = state.instances.lock() {
        for inst in guard.drain(..) {
            #[cfg(windows)]
            let _ = kill_pid(inst.pid);
            count += 1;
        }
    }
    #[cfg(windows)]
    let any_rbx_left = !low_ram::enumerate_roblox_pids(false).is_empty();
    #[cfg(not(windows))]
    let any_rbx_left = false;
    if !any_rbx_left {
        state
            .multi_guard
            .release_and_restore_shared_login_files(&state.data_dir);
    }
    #[cfg(windows)]
    sweep_ghost_tray_icons();
    format!("Stopped {count} tracked Roblox client(s).")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_app_home_and_game_targets() {
        assert_eq!(parse_launch_target("").unwrap(), LaunchTarget::AppHome);
        assert_eq!(parse_launch_target("   ").unwrap(), LaunchTarget::AppHome);
        assert_eq!(
            parse_launch_target("123456789").unwrap(),
            LaunchTarget::Place {
                place_id: 123456789
            }
        );
        assert_eq!(
            parse_launch_target("https://www.roblox.com/games/8737899170/Pet-Simulator-99")
                .unwrap(),
            LaunchTarget::Place {
                place_id: 8737899170
            }
        );
        assert_eq!(
            parse_launch_target(
                "https://www.roblox.com/games/8737899170/Pet-Sim?privateServerLinkCode=abc123"
            )
            .unwrap(),
            LaunchTarget::PrivateServer {
                place_id: 8737899170,
                link_code: "abc123".to_string()
            }
        );
    }

    #[test]
    fn builds_app_and_play_uris_correctly() {
        let app_uri = build_player_uri("TICKET_1", 1700000000, 999, &LaunchTarget::AppHome);
        assert!(app_uri.starts_with("roblox-player:1+launchmode:app+gameinfo:TICKET_1"));
        assert!(!app_uri.contains("placelauncherurl:"));

        let play_uri = build_player_uri(
            "TICKET_2",
            1700000000,
            999,
            &LaunchTarget::Place { place_id: 1818 },
        );
        assert!(play_uri.starts_with("roblox-player:1+launchmode:play+gameinfo:TICKET_2"));
        assert!(play_uri.contains("placelauncherurl:"));
        assert!(play_uri.contains("placeId%3D1818"));
    }
}
