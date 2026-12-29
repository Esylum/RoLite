mod anti_afk;
mod browser_profile;
mod commands;
mod launcher;
mod login_webview;
mod low_ram;
mod roblox_api;
mod state;
mod storage;
mod telemetry;
mod tray;
mod vault;

use state::AppState;
use std::sync::atomic::Ordering;
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Pin ALL WebView2 data/cache strictly onto D:\RoLite\data\ (never C:\AppData\Local)
    let data_dir = state::resolve_data_dir();
    let main_wv_dir = data_dir.join("webview_main");
    let _ = std::fs::create_dir_all(&main_wv_dir);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &main_wv_dir);

    let app = tauri::Builder::default()
        .manage(AppState::new())
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { .. } = event {
                    let state = window.state::<AppState>();
                    let close_to_sleep = state.close_to_sleep.load(Ordering::Relaxed);
                    if !close_to_sleep {
                        state.allow_quit.store(true, Ordering::SeqCst);
                    } else {
                        // Let Tauri close & destroy WebView2 natively (no WM_CLOSE deadlock);
                        // RunEvent::ExitRequested keeps the ~12 MB Rust tray daemon alive.
                        tauri::async_runtime::spawn(async {
                            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                            #[cfg(windows)]
                            let _ = telemetry::trim_self_working_set();
                        });
                    }
                }
            }
        })
        .setup(|app| {
            tray::setup_tray(app.handle())?;
            low_ram::spawn_auto_trim_daemon(app.handle().clone());
            anti_afk::spawn_anti_afk_daemon(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_telemetry,
            commands::get_app_state,
            commands::enter_sleep_to_tray,
            commands::toggle_anti_afk,
            commands::set_close_to_sleep,
            commands::set_active_preset,
            commands::trigger_trim_all,
            commands::trigger_stop_all,
            commands::quit_app,
            commands::list_accounts,
            commands::list_groups,
            commands::create_group,
            commands::open_roblox_login,
            commands::import_cookies,
            commands::validate_account_cookie,
            commands::validate_all_accounts,
            commands::update_account_meta,
            commands::set_main_account,
            commands::delete_account,
            commands::launch_accounts,
            commands::list_running_instances,
            commands::list_launch_logs,
            commands::trim_instance,
            commands::focus_instance,
            commands::minimize_instance,
            commands::kill_instance,
            commands::reset_multi_instance,
            commands::tile_tiny_windows,
            commands::set_ram_press_mb,
            commands::tile_windows_grid,
            commands::restore_all_windows,
            commands::open_account_browser,
            commands::close_all_browser_profiles,
            commands::run_anti_afk_now,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RoLite Tauri application");

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { api, code, .. } => {
            let state = app_handle.state::<AppState>();
            if code.is_none() && !state.allow_quit.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            let state = app_handle.state::<AppState>();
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
        _ => {}
    });
}
