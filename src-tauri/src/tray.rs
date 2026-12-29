use crate::launcher;
use crate::state::AppState;
use crate::telemetry::sample_system_telemetry;
use std::sync::atomic::Ordering;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const TRAY_ID: &str = "rolite-tray";

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    let state = app.state::<AppState>();
    let initial_afk = state.anti_afk_enabled.load(Ordering::Relaxed);

    let open_item = MenuItem::with_id(app, "open", "Open RoLite", true, None::<&str>)?;
    let trim_item = MenuItem::with_id(app, "trim_all", "Trim All RAM Now", true, None::<&str>)?;
    let afk_item = MenuItem::with_id(
        app,
        "toggle_afk",
        if initial_afk {
            "Anti-AFK: ON"
        } else {
            "Anti-AFK: OFF"
        },
        true,
        None::<&str>,
    )?;
    let stop_item = MenuItem::with_id(app, "stop_all", "Stop All Clients", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit RoLite", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&open_item, &trim_item, &afk_item, &stop_item, &sep, &quit_item],
    )?;

    let afk_item_clone = afk_item.clone();

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("RoLite — Active · 0 Alts")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = wake_main_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => {
                let _ = wake_main_window(app);
            }
            "trim_all" => {
                let state = app.state::<AppState>();
                let msg = launcher::trim_all_instances(&state);
                let _ = app.emit("rolite://tray-action", msg);
            }
            "toggle_afk" => {
                let state = app.state::<AppState>();
                let next = !state.anti_afk_enabled.load(Ordering::Relaxed);
                state.anti_afk_enabled.store(next, Ordering::Relaxed);
                let _ = state
                    .storage
                    .set_setting("anti_afk_enabled", if next { "true" } else { "false" });
                let _ = afk_item_clone.set_text(if next {
                    "Anti-AFK: ON"
                } else {
                    "Anti-AFK: OFF"
                });
                let _ = app.emit("rolite://afk-changed", next);
            }
            "stop_all" => {
                let state = app.state::<AppState>();
                let msg = launcher::stop_all_instances(&state);
                let _ = app.emit("rolite://tray-action", msg);
            }
            "quit" => {
                let state = app.state::<AppState>();
                state.allow_quit.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    // Lightweight background tooltip updater (runs even while UI is destroyed in Sleep-to-Tray)
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));
        loop {
            interval.tick().await;
            let state = app_handle.state::<AppState>();
            let snap = sample_system_telemetry(&state.last_cpu_times);
            let active_count = launcher::sample_running_instances(&state).len();
            let mode = if app_handle.get_webview_window("main").is_some() {
                "Active"
            } else {
                "Sleeping"
            };
            let tip = format!(
                "RoLite — {} · {:.1} MB Rust · {} Active",
                mode, snap.rolite_ws_mb, active_count
            );
            if let Some(tray) = app_handle.tray_by_id(TRAY_ID) {
                let _ = tray.set_tooltip(Some(&tip));
            }
        }
    });

    Ok(())
}

/// Destroys the WebView2 window so Chromium renderer memory is released back to Windows.
pub fn sleep_to_tray(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        win.destroy().map_err(|e| e.to_string())?;
    }
    #[cfg(windows)]
    let _ = crate::telemetry::trim_self_working_set();
    Ok(())
}

/// Focuses the existing main window or recreates it in < 400ms if sleeping.
pub fn wake_main_window(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    let main_wv_dir = app.state::<AppState>().data_dir.join("webview_main");
    let _ = std::fs::create_dir_all(&main_wv_dir);

    let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("RoLite")
        .inner_size(1200.0, 760.0)
        .min_inner_size(960.0, 620.0)
        .decorations(false)
        .center()
        .background_color(Color(8, 8, 13, 255))
        .data_directory(main_wv_dir)
        .build()
        .map_err(|e| e.to_string())?;

    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}
