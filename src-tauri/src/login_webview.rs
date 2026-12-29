use crate::roblox_api::{self, COOKIE_PREFIX};
use crate::state::AppState;
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use url::Url;

const LOGIN_LABEL_PREFIX: &str = "login-";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginCompletePayload {
    pub ok: bool,
    pub username: Option<String>,
    pub message: String,
}

/// Removes orphaned `tmp_login_*` WebView2 directories left behind by prior sessions.
pub fn sweep_old_login_dirs(data_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("tmp_login_") {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

fn is_roblox_domain(domain: &str) -> bool {
    let d = domain.trim_start_matches('.').to_ascii_lowercase();
    d == "roblox.com" || d.ends_with(".roblox.com")
}

fn pick_roblosecurity(cookies: Vec<tauri::webview::Cookie<'static>>) -> Option<String> {
    cookies
        .into_iter()
        .find(|c| {
            c.name() == ".ROBLOSECURITY"
                && c.value().starts_with(COOKIE_PREFIX)
                && c.domain().map(is_roblox_domain).unwrap_or(true)
        })
        .map(|c| c.value().to_string())
}

pub async fn open_roblox_login_window(app: AppHandle) -> Result<(), String> {
    // Focus any already-open login window instead of spawning duplicates
    for (existing_label, existing_win) in app.webview_windows() {
        if existing_label.starts_with(LOGIN_LABEL_PREFIX) {
            let _ = existing_win.unminimize();
            let _ = existing_win.show();
            let _ = existing_win.set_focus();
            return Ok(());
        }
    }

    let state = app.state::<AppState>();
    let label = format!("{LOGIN_LABEL_PREFIX}{}", uuid::Uuid::new_v4());
    let tmp_dir = state
        .data_dir
        .join(format!("tmp_login_{}", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(&tmp_dir);

    let blank_url = Url::parse("about:blank").map_err(|e| e.to_string())?;
    let login_url = Url::parse("https://www.roblox.com/login").map_err(|e| e.to_string())?;

    let win = WebviewWindowBuilder::new(&app, &label, WebviewUrl::External(blank_url))
        .title("Sign in to Roblox — RoLite")
        .inner_size(480.0, 740.0)
        .center()
        .decorations(true)
        .incognito(false)
        .visible(true)
        .focused(true)
        .data_directory(tmp_dir.clone())
        .build()
        .map_err(|e| format!("Failed to open Roblox login window: {e}"))?;

    win.navigate(login_url)
        .map_err(|e| format!("Failed to navigate to Roblox login: {e}"))?;
    let _ = win.set_focus();

    let app_handle = app.clone();
    let poll_label = label.clone();
    tauri::async_runtime::spawn(async move {
        let deadline = Instant::now() + Duration::from_secs(15 * 60);
        let check_url = Url::parse("https://www.roblox.com/").unwrap();
        let mut last_tested: Option<(String, Instant)> = None;
        let mut last_notice: Option<String> = None;

        while Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(700)).await;

            let Some(win) = app_handle.get_webview_window(&poll_label) else {
                // User closed the sign-in window before validation succeeded
                if let Some(reason) = last_notice {
                    let _ = app_handle.emit(
                        "rolite://login-complete",
                        LoginCompletePayload {
                            ok: false,
                            username: None,
                            message: reason,
                        },
                    );
                } else {
                    let _ = app_handle.emit("rolite://login-cancelled", ());
                }
                cleanup_dir(&tmp_dir).await;
                return;
            };

            let found = win
                .cookies_for_url(check_url.clone())
                .ok()
                .and_then(pick_roblosecurity)
                .or_else(|| win.cookies().ok().and_then(pick_roblosecurity));

            let Some(cookie_val) = found else {
                continue;
            };

            // Throttle re-validation of the same cookie to every 2.5s while user finishes a prompt
            if let Some((ref prev_cookie, prev_at)) = last_tested {
                if prev_cookie == &cookie_val && prev_at.elapsed() < Duration::from_millis(2500) {
                    continue;
                }
            }
            last_tested = Some((cookie_val.clone(), Instant::now()));

            let state = app_handle.state::<AppState>();
            match roblox_api::validate_cookie(&state.http, &cookie_val).await {
                Ok(validated) => {
                    let final_cookie = validated.rotated_cookie.as_deref().unwrap_or(&cookie_val);
                    match state.storage.upsert_account(
                        &state.vault,
                        validated.roblox_user_id,
                        &validated.username,
                        &validated.display_name,
                        &validated.avatar_url,
                        final_cookie,
                        None,
                    ) {
                        Ok(acc) => {
                            let _ = win.destroy();
                            let _ = app_handle.emit("rolite://accounts-changed", ());
                            let _ = app_handle.emit(
                                "rolite://login-complete",
                                LoginCompletePayload {
                                    ok: true,
                                    username: Some(acc.username.clone()),
                                    message: format!(
                                        "Signed in & saved {} permanently in encrypted vault.",
                                        acc.username
                                    ),
                                },
                            );
                            cleanup_dir(&tmp_dir).await;
                            return;
                        }
                        Err(err) => {
                            let _ = win.destroy();
                            let _ = app_handle.emit(
                                "rolite://login-complete",
                                LoginCompletePayload {
                                    ok: false,
                                    username: None,
                                    message: format!("Failed to save account: {err}"),
                                },
                            );
                            cleanup_dir(&tmp_dir).await;
                            return;
                        }
                    }
                }
                Err(err) => {
                    // Keep the sign-in window OPEN so the user can complete 2FA / moderation / challenge!
                    let msg = err.to_string();
                    if last_notice.as_deref() != Some(msg.as_str()) {
                        let _ = app_handle.emit("rolite://login-notice", msg.clone());
                        last_notice = Some(msg);
                    }
                }
            }
        }

        if let Some(win) = app_handle.get_webview_window(&poll_label) {
            let _ = win.destroy();
        }
        cleanup_dir(&tmp_dir).await;
    });

    Ok(())
}

async fn cleanup_dir(dir: &Path) {
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(350)).await;
        if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            break;
        }
    }
}
