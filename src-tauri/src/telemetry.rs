use serde::Serialize;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemTelemetry {
    pub total_phys_mb: u64,
    pub avail_phys_mb: u64,
    pub used_phys_mb: u64,
    pub phys_load_pct: u32,
    pub total_commit_mb: u64,
    pub avail_commit_mb: u64,
    pub used_commit_mb: u64,
    pub commit_load_pct: u32,
    pub cpu_usage_pct: f32,
    pub logical_cores: u32,
    pub rolite_ws_mb: f32,
    pub rolite_commit_mb: f32,
    pub capacity_ultra_density: u32,
    pub capacity_balanced: u32,
}

pub fn estimate_capacity(total_phys_mb: u64, total_commit_mb: u64, logical_cores: u32) -> (u32, u32) {
    // Reserve ~4.5 GB physical RAM & ~5.5 GB commit for Windows + OS + RoLite
    let usable_phys = total_phys_mb.saturating_sub(4608);
    let usable_commit = total_commit_mb.saturating_sub(5632);
    let cores = logical_cores.max(2) as u64;

    // Ultra-Density: ~650 MB effective physical+OS overhead per alt, ~1,350 MB commit, ~2.0 alts/thread
    let ud_phys = usable_phys / 650;
    let ud_commit = usable_commit / 1350;
    let ud_cores = cores * 2;
    let ultra_density = ud_phys.min(ud_commit).min(ud_cores).max(1) as u32;

    // Balanced: ~1,050 MB effective overhead, ~1,600 MB commit, ~1.25 alts/thread
    let bal_phys = usable_phys / 1050;
    let bal_commit = usable_commit / 1600;
    let bal_cores = (cores * 5) / 4;
    let balanced = bal_phys.min(bal_commit).min(bal_cores).max(1) as u32;

    (ultra_density, balanced)
}

#[cfg(windows)]
pub fn sample_system_telemetry(last_cpu_times: &Mutex<Option<(u64, u64, u64)>>) -> SystemTelemetry {
    use std::mem::size_of;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetSystemTimes};

    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(4);

    let (total_phys_mb, avail_phys_mb, phys_load_pct, total_commit_mb, avail_commit_mb) = unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            (
                mem.ullTotalPhys / (1024 * 1024),
                mem.ullAvailPhys / (1024 * 1024),
                mem.dwMemoryLoad,
                mem.ullTotalPageFile / (1024 * 1024),
                mem.ullAvailPageFile / (1024 * 1024),
            )
        } else {
            (16384, 8192, 50, 24576, 12288)
        }
    };

    let used_phys_mb = total_phys_mb.saturating_sub(avail_phys_mb);
    let used_commit_mb = total_commit_mb.saturating_sub(avail_commit_mb);
    let commit_load_pct = if total_commit_mb > 0 {
        ((used_commit_mb * 100) / total_commit_mb).min(100) as u32
    } else {
        0
    };

    let cpu_usage_pct = unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            let idle_u = filetime_to_u64(idle);
            let kernel_u = filetime_to_u64(kernel);
            let user_u = filetime_to_u64(user);
            let mut guard = last_cpu_times.lock().ok();
            let pct = if let Some(Some((prev_i, prev_k, prev_u))) = guard.as_deref() {
                let di = idle_u.saturating_sub(*prev_i);
                let dk = kernel_u.saturating_sub(*prev_k);
                let du = user_u.saturating_sub(*prev_u);
                let total = dk.saturating_add(du);
                if total > 0 {
                    let busy = total.saturating_sub(di);
                    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
                } else {
                    0.0
                }
            } else {
                0.0
            };
            if let Some(ref mut slot) = guard {
                **slot = Some((idle_u, kernel_u, user_u));
            }
            (pct * 10.0).round() / 10.0
        } else {
            0.0
        }
    };

    let (rolite_ws_mb, rolite_commit_mb) = unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX::default();
        let cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ptr = &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS;
        if GetProcessMemoryInfo(GetCurrentProcess(), ptr, cb).is_ok() {
            let ws = pmc.WorkingSetSize as f32 / (1024.0 * 1024.0);
            let priv_c = pmc.PrivateUsage as f32 / (1024.0 * 1024.0);
            ((ws * 10.0).round() / 10.0, (priv_c * 10.0).round() / 10.0)
        } else {
            (0.0, 0.0)
        }
    };

    let (capacity_ultra_density, capacity_balanced) =
        estimate_capacity(total_phys_mb, total_commit_mb, logical_cores);

    SystemTelemetry {
        total_phys_mb,
        avail_phys_mb,
        used_phys_mb,
        phys_load_pct,
        total_commit_mb,
        avail_commit_mb,
        used_commit_mb,
        commit_load_pct,
        cpu_usage_pct,
        logical_cores,
        rolite_ws_mb,
        rolite_commit_mb,
        capacity_ultra_density,
        capacity_balanced,
    }
}

#[cfg(windows)]
fn filetime_to_u64(ft: windows::Win32::Foundation::FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[cfg(windows)]
pub fn trim_self_working_set() -> Result<(f32, f32), String> {
    use std::mem::size_of;
    use windows::Win32::System::ProcessStatus::{
        EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::GetCurrentProcess;

    let read_ws = || unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX::default();
        let cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ptr = &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS;
        if GetProcessMemoryInfo(GetCurrentProcess(), ptr, cb).is_ok() {
            ((pmc.WorkingSetSize as f32 / (1024.0 * 1024.0)) * 10.0).round() / 10.0
        } else {
            0.0
        }
    };

    let before = read_ws();
    unsafe {
        EmptyWorkingSet(GetCurrentProcess()).map_err(|e| format!("EmptyWorkingSet failed: {e}"))?;
    }
    let after = read_ws();
    Ok((before, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_estimator_scales_sensibly() {
        let (ud_16, bal_16) = estimate_capacity(16384, 32768, 12);
        assert!(ud_16 >= 12 && ud_16 <= 20);
        assert!(bal_16 >= 8 && bal_16 < ud_16);

        let (ud_32, bal_32) = estimate_capacity(32768, 49152, 16);
        assert!(ud_32 >= 24);
        assert!(bal_32 >= 16 && bal_32 < ud_32);

        // Low pagefile bottleneck clamps estimate safely
        let (ud_low_pf, _) = estimate_capacity(32768, 8192, 16);
        assert!(ud_low_pf <= 2);
    }

    #[cfg(windows)]
    #[test]
    fn win32_telemetry_returns_nonzero_ram() {
        let last = Mutex::new(None);
        let snap = sample_system_telemetry(&last);
        assert!(snap.total_phys_mb > 1024);
        assert!(snap.total_commit_mb >= snap.total_phys_mb);
        assert!(snap.rolite_ws_mb > 0.0);
        assert!(snap.logical_cores >= 1);
    }
}
