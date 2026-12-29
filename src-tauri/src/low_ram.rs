use crate::launcher;
use crate::state::AppState;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Safe RAII wrapper around a Windows Job Object handle so CPU rate caps live
/// for the lifetime of the tracked Roblox instance and close cleanly on exit.
pub struct JobHandle {
    #[cfg(windows)]
    raw: isize,
}

#[cfg(windows)]
unsafe impl Send for JobHandle {}
#[cfg(windows)]
unsafe impl Sync for JobHandle {}

impl Drop for JobHandle {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            use windows::Win32::Foundation::{CloseHandle, HANDLE};
            if self.raw != 0 {
                let _ = CloseHandle(HANDLE(self.raw as *mut core::ffi::c_void));
            }
        }
    }
}

#[cfg(windows)]
#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTSetProcessSchedulingPriorityClass(
        process: windows::Win32::Foundation::HANDLE,
        priority: i32,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "ntdll")]
extern "system" {
    fn NtSetInformationProcess(
        process: windows::Win32::Foundation::HANDLE,
        class: u32,
        info: *const core::ffi::c_void,
        len: u32,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetProcessWorkingSetSizeEx(
        hprocess: windows::Win32::Foundation::HANDLE,
        dwminimumworkingsetsize: usize,
        dwmaximumworkingsetsize: usize,
        flags: u32,
    ) -> i32;
}

// QUOTA_LIMITS_HARDWS_MIN_DISABLE (0x2) | QUOTA_LIMITS_HARDWS_MAX_ENABLE (0x4)
#[cfg(windows)]
const QUOTA_LIMITS_HARDWS_MAX_CAP: u32 = 0x0000_0002 | 0x0000_0004;

/// Hard-clamps a process's physical Working Set ceiling to `max_mb` MB using
/// `SetProcessWorkingSetSizeEx` (no memory injection, no `PROCESS_VM_READ`)
/// and immediately trims idle pages via `EmptyWorkingSet`.
#[cfg(windows)]
pub fn press_process_ram(pid: u32, max_mb: u32) -> Result<(f32, f32), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    let before = launcher::query_pid_memory(pid).map(|m| m.0).unwrap_or(0.0);
    let clamped_mb = max_mb.clamp(40, 2048) as usize;
    let min_bytes: usize = 4 * 1024 * 1024;
    let max_bytes: usize = clamped_mb * 1024 * 1024;

    unsafe {
        let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|e| format!("OpenProcess press failed: {e}"))?;

        let _ = SetProcessWorkingSetSizeEx(handle, min_bytes, max_bytes, QUOTA_LIMITS_HARDWS_MAX_CAP);
        let trim_res = EmptyWorkingSet(handle);
        let _ = CloseHandle(handle);
        trim_res.map_err(|e| format!("EmptyWorkingSet failed: {e}"))?;
    }

    let after = launcher::query_pid_memory(pid).map(|m| m.0).unwrap_or(0.0);
    Ok((before, after))
}

#[cfg(not(windows))]
pub fn press_process_ram(_pid: u32, _max_mb: u32) -> Result<(f32, f32), String> {
    Ok((0.0, 0.0))
}

/// Releases any hard Working Set cap (e.g. if user switches RAM Press to Off).
#[cfg(windows)]
pub fn clear_ram_press(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA};

    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SET_QUOTA, false, pid) {
            let _ = SetProcessWorkingSetSizeEx(handle, usize::MAX, usize::MAX, 0);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
pub fn clear_ram_press(_pid: u32) {}

#[cfg(windows)]
pub fn is_below_normal_priority(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetPriorityClass, OpenProcess, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return true;
        };
        let prio = GetPriorityClass(h);
        let _ = CloseHandle(h);
        prio == BELOW_NORMAL_PRIORITY_CLASS.0 || prio == IDLE_PRIORITY_CLASS.0
    }
}

#[cfg(not(windows))]
pub fn is_below_normal_priority(_pid: u32) -> bool {
    true
}

/// Applies full Windows Low-RAM & Low-Priority OS tier to a non-MAIN Roblox alt:
/// - `MEMORY_PRIORITY_VERY_LOW` (aggressive page eviction)
/// - `EcoQoS` (`EXECUTION_SPEED | IGNORE_TIMER_RESOLUTION`)
/// - `BELOW_NORMAL_PRIORITY_CLASS`
/// - `GPU_BELOW_NORMAL` (`D3DKMTSetProcessSchedulingPriorityClass`)
/// - `IO_LOW` (`NtSetInformationProcess`)
/// - Optional Windows Job Object hard CPU rate cap (`cpu_cap_pct`)
#[cfg(windows)]
pub fn apply_low_ram_tier(pid: u32, cpu_cap_pct: Option<u8>) -> Option<Arc<JobHandle>> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
        SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
        JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
        JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, ProcessMemoryPriority, ProcessPowerThrottling, SetPriorityClass,
        SetProcessInformation, BELOW_NORMAL_PRIORITY_CLASS, MEMORY_PRIORITY_INFORMATION,
        MEMORY_PRIORITY_VERY_LOW, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
        PROCESS_TERMINATE,
    };

    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
            let mem_prio = MEMORY_PRIORITY_INFORMATION {
                MemoryPriority: MEMORY_PRIORITY_VERY_LOW,
            };
            let _ = SetProcessInformation(
                h,
                ProcessMemoryPriority,
                &mem_prio as *const _ as *const c_void,
                size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
            );

            let both_mask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION;
            let eco_both = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: both_mask,
                StateMask: both_mask,
            };
            if SetProcessInformation(
                h,
                ProcessPowerThrottling,
                &eco_both as *const _ as *const c_void,
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
            .is_err()
            {
                let eco_speed = PROCESS_POWER_THROTTLING_STATE {
                    Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                };
                let _ = SetProcessInformation(
                    h,
                    ProcessPowerThrottling,
                    &eco_speed as *const _ as *const c_void,
                    size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                );
            }

            let _ = SetPriorityClass(h, BELOW_NORMAL_PRIORITY_CLASS);
            let _ = D3DKMTSetProcessSchedulingPriorityClass(h, 1); // GPU_BELOW_NORMAL
            let io_low: u32 = 1;
            let _ = NtSetInformationProcess(h, 33, &io_low as *const _ as *const c_void, 4);

            let _ = CloseHandle(h);
        }

        let cap = cpu_cap_pct?;
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
            ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                CpuRate: (cap.clamp(5, 100) as u32) * 100,
            },
        };
        let set_ok = SetInformationJobObject(
            job,
            JobObjectCpuRateControlInformation,
            &info as *const _ as *const c_void,
            size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
        )
        .is_ok();

        if !set_ok {
            let _ = CloseHandle(job);
            return None;
        }

        let assigned = match OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid) {
            Ok(ph) => {
                let ok = AssignProcessToJobObject(job, ph).is_ok();
                let _ = CloseHandle(ph);
                ok
            }
            Err(_) => false,
        };

        if assigned {
            Some(Arc::new(JobHandle { raw: job.0 as isize }))
        } else {
            let _ = CloseHandle(job);
            None
        }
    }
}

#[cfg(not(windows))]
pub fn apply_low_ram_tier(_pid: u32, _cpu_cap_pct: Option<u8>) -> Option<Arc<JobHandle>> {
    None
}

// ================= ISOLATED D: ALT RUNTIME & POTATO FFLAGS =================

const POTATO_FFLAGS: &[(&str, &str)] = &[
    ("DFIntCSGLevelOfDetailSwitchingDistance", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL12", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL23", "0"),
    ("DFIntCSGLevelOfDetailSwitchingDistanceL34", "0"),
    ("DFFlagTextureQualityOverrideEnabled", "True"),
    ("DFIntTextureQualityOverride", "0"),
    ("FIntDebugForceMSAASamples", "1"),
    ("FIntFRMMinGrassDistance", "0"),
    ("FIntFRMMaxGrassDistance", "0"),
    ("DFIntDebugFRMQualityLevelOverride", "1"),
    ("FFlagDebugSkyGray", "True"),
    ("DFFlagDebugPauseVoxelizer", "True"),
];

const ALT_FPS_FFLAG: (&str, &str) = ("DFIntTaskSchedulerTargetFps", "15");

fn copy_dir_recursive(src: &Path, dst: &Path, skip_top_client_settings: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if skip_top_client_settings && name.to_string_lossy().eq_ignore_ascii_case("ClientSettings")
        {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path, false)?;
        } else if file_type.is_file() {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// Mirrors the official Roblox version folder into `D:\RoLite\data\roblox_runtime\<version>\`
/// and applies potato FFlags **only** inside that isolated copy — zero writes to OG Roblox
/// or `GlobalBasicSettings_13.xml`.
pub fn prepare_isolated_alt_runtime(
    data_dir: &Path,
    og_exe: &Path,
    potato: bool,
) -> Result<PathBuf, String> {
    let og_dir = og_exe
        .parent()
        .ok_or_else(|| "Invalid OG Roblox executable directory.".to_string())?;
    let version_name = og_dir
        .file_name()
        .ok_or_else(|| "Could not determine Roblox version folder name.".to_string())?;
    let og_size = std::fs::metadata(og_exe)
        .map_err(|e| format!("Failed to stat OG RobloxPlayerBeta.exe: {e}"))?
        .len();

    let runtime_root = data_dir.join("roblox_runtime");
    std::fs::create_dir_all(&runtime_root)
        .map_err(|e| format!("Failed to create roblox_runtime dir: {e}"))?;

    // Best-effort prune of stale version folders so D: doesn't accumulate old Roblox builds
    if let Ok(entries) = std::fs::read_dir(&runtime_root) {
        for entry in entries.flatten() {
            if entry.file_name() != version_name && entry.path().is_dir() {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    let dst_dir = runtime_root.join(version_name);
    let dst_exe = dst_dir.join("RobloxPlayerBeta.exe");
    let up_to_date = dst_exe
        .metadata()
        .map(|m| m.is_file() && m.len() == og_size)
        .unwrap_or(false);

    if !up_to_date {
        copy_dir_recursive(og_dir, &dst_dir, true)
            .map_err(|e| format!("Failed to mirror Roblox runtime to D:: {e}"))?;
    }

    let fflags_dir = dst_dir.join("ClientSettings");
    let fflags_path = fflags_dir.join("ClientAppSettings.json");
    if potato {
        std::fs::create_dir_all(&fflags_dir)
            .map_err(|e| format!("Failed to create isolated ClientSettings dir: {e}"))?;
        let mut entries: Vec<(&str, &str)> = POTATO_FFLAGS.to_vec();
        entries.push(ALT_FPS_FFLAG);
        let json = merge_fflags_json(None, &entries)
            .ok_or_else(|| "Failed to serialize potato ClientAppSettings.json".to_string())?;
        std::fs::write(&fflags_path, json)
            .map_err(|e| format!("Failed to write isolated ClientAppSettings.json: {e}"))?;
    } else if fflags_path.exists() {
        let _ = std::fs::remove_file(&fflags_path);
    }

    Ok(dst_exe)
}

/// Cleans up any leftover `config_backup` snapshots written by pre-v0.4.2 builds.
pub fn recover_backups_on_startup(data_dir: &Path) {
    let backup_dir = data_dir.join("config_backup");
    if !backup_dir.exists() {
        return;
    }

    let xml_path_file = backup_dir.join("GlobalBasicSettings_13.xml.path");
    let xml_bak = backup_dir.join("GlobalBasicSettings_13.xml.bak");
    if let (Ok(target), Ok(orig)) = (
        std::fs::read_to_string(&xml_path_file),
        std::fs::read(&xml_bak),
    ) {
        let _ = std::fs::write(target.trim(), orig);
    }
    let _ = std::fs::remove_file(&xml_path_file);
    let _ = std::fs::remove_file(&xml_bak);

    let ff_path_file = backup_dir.join("ClientAppSettings.json.path");
    let ff_bak = backup_dir.join("ClientAppSettings.json.bak");
    let ff_created = backup_dir.join("ClientAppSettings.json.created");
    if let Ok(target) = std::fs::read_to_string(&ff_path_file) {
        if let Ok(orig) = std::fs::read(&ff_bak) {
            let _ = std::fs::write(target.trim(), orig);
        } else if ff_created.exists() {
            let _ = std::fs::remove_file(target.trim());
        }
    }
    let _ = std::fs::remove_file(&ff_path_file);
    let _ = std::fs::remove_file(&ff_bak);
    let _ = std::fs::remove_file(&ff_created);
}

pub fn merge_fflags_json(existing: Option<&str>, entries: &[(&str, &str)]) -> Option<String> {
    let mut map: Map<String, Value> = match existing.map(str::trim) {
        None | Some("") => Map::new(),
        Some(text) => serde_json::from_str(text).ok()?,
    };
    for (k, v) in entries {
        map.insert((*k).to_string(), Value::String((*v).to_string()));
    }
    serde_json::to_string_pretty(&map).ok()
}

// ================= WINDOW TITLE TAGGING / SHRINK / GRID TILER =================

#[cfg(windows)]
pub fn find_window_for_pid(pid: u32) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER,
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
            let owner = GetWindow(hwnd, GW_OWNER);
            if owner.is_err() || owner.ok().is_some_and(|h| h.0.is_null()) {
                ctx.found = Some(hwnd);
                return BOOL(0);
            }
            if ctx.found.is_none() {
                ctx.found = Some(hwnd);
            }
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        target_pid: pid,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found
}

#[cfg(windows)]
pub fn set_window_title(pid: u32, title: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;

    if let Some(hwnd) = find_window_for_pid(pid) {
        let wide = HSTRING::from(title);
        unsafe {
            let _ = SetWindowTextW(hwnd, &wide);
        }
    }
}

#[cfg(windows)]
pub fn restore_all_windows(pids: &[u32]) -> usize {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_RESTORE};
    let mut restored = 0usize;
    for &pid in pids {
        if let Some(hwnd) = find_window_for_pid(pid) {
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            restored += 1;
        }
    }
    restored
}

#[cfg(not(windows))]
pub fn restore_all_windows(_pids: &[u32]) -> usize {
    0
}

#[cfg(windows)]
fn get_screen_work_area() -> (i32, i32, i32, i32) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    (
        rect.left,
        rect.top,
        (rect.right - rect.left).max(640),
        (rect.bottom - rect.top).max(480),
    )
}

#[cfg(windows)]
pub fn tile_windows_grid(pids: &[u32], cols: usize, rows: usize) -> usize {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE,
    };

    let c = cols.max(1);
    let r = rows.max(1);
    let (left, top, area_w, area_h) = get_screen_work_area();
    let cell_w = (area_w / c as i32).max(200);
    let cell_h = (area_h / r as i32).max(150);

    let mut tiled = 0usize;
    for (idx, &pid) in pids.iter().enumerate() {
        if let Some(hwnd) = find_window_for_pid(pid) {
            let col = (idx % c) as i32;
            let row = ((idx / c) % r) as i32;
            let x = left + col * cell_w;
            let y = top + row * cell_h;
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    x,
                    y,
                    cell_w,
                    cell_h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            tiled += 1;
        }
    }
    tiled
}

#[cfg(not(windows))]
pub fn tile_windows_grid(_pids: &[u32], _cols: usize, _rows: usize) -> usize {
    0
}

#[cfg(windows)]
pub fn tile_windows_tiny(pids: &[u32]) -> usize {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE,
    };

    let (left, top, area_w, _) = get_screen_work_area();
    let w = 260;
    let h = 180;
    let cols = ((area_w - 20) / (w + 10)).max(1) as usize;

    let mut tiled = 0usize;
    for (idx, &pid) in pids.iter().enumerate() {
        if let Some(hwnd) = find_window_for_pid(pid) {
            let x = left + 10 + ((idx % cols) as i32) * (w + 10);
            let y = top + 10 + ((idx / cols) as i32) * (h + 10);
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    x,
                    y,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            tiled += 1;
        }
    }
    tiled
}

#[cfg(windows)]
pub fn enumerate_roblox_pids(include_crash_handlers: bool) -> Vec<u32> {
    use std::mem::size_of;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut pids = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return pids;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let is_player = name.eq_ignore_ascii_case("RobloxPlayerBeta.exe");
                let is_crash =
                    include_crash_handlers && name.eq_ignore_ascii_case("RobloxCrashHandler.exe");
                if is_player || is_crash {
                    pids.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    pids
}

#[cfg(windows)]
pub fn kill_all_roblox_processes() -> usize {
    let pids = enumerate_roblox_pids(true);
    let mut killed = 0usize;
    for pid in pids {
        if launcher::kill_pid(pid).is_ok() {
            killed += 1;
        }
    }
    killed
}

// ================= FAST 8-SECOND HARD RAM-PRESS DAEMON (60–100 MB) =================

pub fn spawn_auto_trim_daemon(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(8));
        loop {
            interval.tick().await;
            let state = app.state::<AppState>();
            let cap_mb = state.ram_press_mb.load(Ordering::Relaxed);
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);

            // Only inspect and compress RoLite-tracked instances so external OG Roblox is never touched.
            let tracked: Vec<(u32, String, bool, bool, bool)> = state
                .instances
                .lock()
                .map(|g| {
                    g.iter()
                        .map(|i| {
                            // Boot-grace guard: never starve a client during its first 20s of startup
                            let matured = now_ms.saturating_sub(i.started_at_ms) >= 20_000;
                            (i.pid, i.username.clone(), i.is_main, matured, i.eco_qos)
                        })
                        .collect()
                })
                .unwrap_or_default();

            #[cfg(windows)]
            {
                for (pid, username, is_main, matured, eco_qos) in tracked {
                    if !matured || find_window_for_pid(pid).is_none() {
                        continue;
                    }
                    let Some((mut ws_mb, _)) = launcher::query_pid_memory(pid) else {
                        continue;
                    };

                    if let Ok(mut guard) = state.instances.lock() {
                        if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                            if ws_mb > inst.peak_ws_mb {
                                inst.peak_ws_mb = ws_mb;
                            }
                        }
                    }

                    if !is_main && cap_mb > 0 {
                        // Always ensure Low-RAM priority/EcoQoS sticks even if WS was capped early
                        // or Roblox reset its own PriorityClass back to Normal.
                        if !eco_qos || !is_below_normal_priority(pid) {
                            let _ = apply_low_ram_tier(pid, None);
                            if let Ok(mut guard) = state.instances.lock() {
                                if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                                    inst.eco_qos = true;
                                }
                            }
                        }
                        if ws_mb > (cap_mb as f32 + 12.0) {
                            if let Ok((before, after)) = press_process_ram(pid, cap_mb) {
                                ws_mb = after;
                                if let Ok(mut guard) = state.instances.lock() {
                                    if let Some(inst) = guard.iter_mut().find(|i| i.pid == pid) {
                                        if before > inst.peak_ws_mb {
                                            inst.peak_ws_mb = before;
                                        }
                                        inst.recently_trimmed = true;
                                    }
                                }
                            }
                        }
                    }

                    // Tag each tracked Roblox window titlebar with "@username — XX MB · RoLite"
                    let tag = if is_main { "MAIN" } else { "RoLite" };
                    let title = format!("@{username} — {ws_mb:.0} MB · {tag}");
                    set_window_title(pid, &title);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates_alt_runtime_and_fflags_without_touching_og() {
        let base = std::env::temp_dir().join(format!("rolite_iso_test_{}", uuid::Uuid::new_v4()));
        let og_dir = base.join("og").join("version-abc");
        let og_cs = og_dir.join("ClientSettings");
        let data_dir = base.join("data");
        let old_alt = data_dir.join("roblox_runtime").join("version-old");
        std::fs::create_dir_all(&og_cs).unwrap();
        std::fs::create_dir_all(&old_alt).unwrap();

        let og_exe = og_dir.join("RobloxPlayerBeta.exe");
        std::fs::write(&og_exe, b"fake-roblox-binary").unwrap();
        let og_ff = og_cs.join("ClientAppSettings.json");
        std::fs::write(&og_ff, r#"{"OgOnly":"keep"}"#).unwrap();

        // Potato mode mirrors binary, prunes old version, skips OG ClientSettings, writes potato FFlags
        let dst_exe = prepare_isolated_alt_runtime(&data_dir, &og_exe, true).expect("prep potato");
        assert!(dst_exe.exists());
        assert!(dst_exe.starts_with(data_dir.join("roblox_runtime").join("version-abc")));
        assert!(!old_alt.exists());

        let dst_ff = dst_exe
            .parent()
            .unwrap()
            .join("ClientSettings")
            .join("ClientAppSettings.json");
        let parsed: Value =
            serde_json::from_str(&std::fs::read_to_string(&dst_ff).unwrap()).unwrap();
        assert_eq!(parsed["DFIntTaskSchedulerTargetFps"], "15");
        assert_eq!(parsed["DFIntTextureQualityOverride"], "0");
        assert!(parsed.get("OgOnly").is_none());

        // Balanced mode removes isolated ClientAppSettings.json while keeping OG untouched
        let dst_exe2 =
            prepare_isolated_alt_runtime(&data_dir, &og_exe, false).expect("prep balanced");
        assert_eq!(dst_exe2, dst_exe);
        assert!(!dst_ff.exists());
        assert_eq!(
            std::fs::read_to_string(&og_ff).unwrap(),
            r#"{"OgOnly":"keep"}"#
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn merges_potato_fflags_preserving_existing() {
        let existing = r#"{ "CustomFlag": "Hello" }"#;
        let merged = merge_fflags_json(Some(existing), POTATO_FFLAGS).expect("merge");
        let parsed: Value = serde_json::from_str(&merged).expect("parse");
        assert_eq!(parsed["CustomFlag"], "Hello");
        assert_eq!(parsed["DFIntTextureQualityOverride"], "0");
        assert_eq!(parsed["FIntFRMMaxGrassDistance"], "0");
    }
}
