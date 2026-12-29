use crate::launcher::{MultiGuard, TrackedInstance};
use crate::roblox_api;
use crate::storage::Storage;
use crate::vault::Vault;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub struct AppState {
    pub allow_quit: AtomicBool,
    pub close_to_sleep: AtomicBool,
    pub anti_afk_enabled: AtomicBool,
    pub ram_press_mb: AtomicU32,
    pub next_afk_pulse_sec: AtomicU64,
    pub active_preset: Mutex<String>,
    pub data_dir: PathBuf,
    pub last_cpu_times: Mutex<Option<(u64, u64, u64)>>,
    pub vault: Vault,
    pub storage: Storage,
    pub http: reqwest::Client,
    pub instances: Arc<Mutex<Vec<TrackedInstance>>>,
    pub multi_guard: MultiGuard,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub close_to_sleep: bool,
    pub anti_afk_enabled: bool,
    pub ram_press_mb: u32,
    pub next_afk_pulse_sec: u64,
    pub active_preset: String,
    pub data_dir: String,
    pub version: String,
    pub active_instances_count: u32,
    pub multi_instance_active: bool,
}

impl AppState {
    pub fn new() -> Self {
        let data_dir = resolve_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        crate::login_webview::sweep_old_login_dirs(&data_dir);
        crate::low_ram::recover_backups_on_startup(&data_dir);
        crate::launcher::recover_og_roblox_backup(&data_dir);

        let vault = Vault::open_or_create(&data_dir).expect("initialize encrypted vault");
        let storage = Storage::open(&data_dir).expect("initialize SQLite storage");

        let close_to_sleep = storage
            .get_setting("close_to_sleep")
            .map(|v| v != "false")
            .unwrap_or(true);
        let anti_afk_enabled = storage
            .get_setting("anti_afk_enabled")
            .map(|v| v == "true")
            .unwrap_or(false);
        let active_preset = storage
            .get_setting("active_preset")
            .unwrap_or_else(|| "ultra-density".to_string());
        let ram_press_mb = storage
            .get_setting("ram_press_mb")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(90);

        let multi_guard = MultiGuard::acquire();

        Self {
            allow_quit: AtomicBool::new(false),
            close_to_sleep: AtomicBool::new(close_to_sleep),
            anti_afk_enabled: AtomicBool::new(anti_afk_enabled),
            ram_press_mb: AtomicU32::new(ram_press_mb),
            next_afk_pulse_sec: AtomicU64::new(0),
            active_preset: Mutex::new(active_preset),
            data_dir,
            last_cpu_times: Mutex::new(None),
            vault,
            storage,
            http: roblox_api::build_http_client(),
            instances: Arc::new(Mutex::new(Vec::new())),
            multi_guard,
        }
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let preset = self
            .active_preset
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "ultra-density".to_string());
        let active_count = self
            .instances
            .lock()
            .map(|g| g.len() as u32)
            .unwrap_or(0);

        AppStateSnapshot {
            close_to_sleep: self.close_to_sleep.load(Ordering::Relaxed),
            anti_afk_enabled: self.anti_afk_enabled.load(Ordering::Relaxed),
            ram_press_mb: self.ram_press_mb.load(Ordering::Relaxed),
            next_afk_pulse_sec: self.next_afk_pulse_sec.load(Ordering::Relaxed),
            active_preset: preset,
            data_dir: self.data_dir.to_string_lossy().to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            active_instances_count: active_count,
            multi_instance_active: self.multi_guard.is_active(),
        }
    }
}

pub fn resolve_data_dir() -> PathBuf {
    let default_portable = PathBuf::from(r"D:\RoLite\data");
    if PathBuf::from(r"D:\RoLite").exists() {
        return default_portable;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("data")))
        .unwrap_or(default_portable)
}
