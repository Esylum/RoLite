use crate::launcher;
use crate::state::AppState;
use std::collections::HashMap;
use tauri::webview::Cookie;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use url::Url;

const BROWSE_PREFIX: &str = "browse-";

/// Extracts a Place ID or Private Server link from a `roblox-player:` / `roblox:` URL
/// intercepted when the user clicks **Play** inside a persistent Web Profile window.
pub fn extract_target_from_protocol_url(url: &Url) -> Option<String> {
    let scheme = url.scheme().to_ascii_lowercase();
    if scheme == "roblox" {
        let mut pairs: HashMap<String, String> = url.query_pairs().into_owned().collect();
        if pairs.is_empty() {
            // Handle `roblox://placeId=1818&linkCode=xyz` (no `?` separator)
            let rest = url.as_str().get(9..).unwrap_or("").trim_start_matches('/');
            for (k, v) in url::form_urlencoded::parse(rest.as_bytes()) {
                pairs.insert(k.into_owned(), v.into_owned());
            }
        }
        let pid = pairs.get("placeId").or_else(|| pairs.get("placeid"))?;
        if let Some(code) = pairs.get("linkCode") {
            return Some(format!(
                "https://www.roblox.com/games/{pid}/game?privateServerLinkCode={code}"
            ));
        }
        return Some(pid.clone());
    }

    if scheme == "roblox-player" {
        let full = url.as_str();
        let rest = full
            .get(14..)
            .unwrap_or("")
            .split('+')
            .find_map(|p| p.strip_prefix("placelauncherurl:"))?;
        let pair = format!("u={rest}");
        let (_, decoded) = url::form_urlencoded::parse(pair.as_bytes()).next()?;
        let inner = Url::parse(&decoded).ok()?;
        let q: HashMap<_, _> = inner.query_pairs().into_owned().collect();
        let pid = q.get("placeId").or_else(|| q.get("placeid"))?;
        if let Some(code) = q.get("linkCode") {
            return Some(format!(
                "https://www.roblox.com/games/{pid}/game?privateServerLinkCode={code}"
            ));
        }
        return Some(pid.clone());
    }

    None
}

fn is_allowed_browse_url(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    url.host_str().is_some_and(|h| {
        let d = h.to_ascii_lowercase();
        d == "roblox.com"
            || d.ends_with(".roblox.com")
            || d == "rbxcdn.com"
            || d.ends_with(".rbxcdn.com")
    })
}

/// Opens a persistent local browser profile for `account_id` saved on SSD under
/// `D:\RoLite\data\profiles\acc_<roblox_user_id>\`. Clicking Play on roblox.com inside
/// this window is intercepted and launched through RoLite's Multi-Instance + RAM-Press engine.
pub async fn open_account_browser(app: AppHandle, account_id: i64) -> Result<String, String> {
    let label = format!("{BROWSE_PREFIX}{account_id}");
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok("Focused existing web profile window.".to_string());
    }

    let state = app.state::<AppState>();
    let summary = state.storage.get_account_summary(account_id)?;
    let (_, cookie) = state.storage.get_account_cookie(&state.vault, account_id)?;

    let profile_dir = state
        .data_dir
        .join("profiles")
        .join(format!("acc_{}", summary.roblox_user_id));
    let _ = std::fs::create_dir_all(&profile_dir);

    let blank_url = Url::parse("about:blank").map_err(|e| e.to_string())?;
    let home_url = Url::parse("https://www.roblox.com/home").map_err(|e| e.to_string())?;

    let app_for_nav = app.clone();
    let username = summary.username.clone();

    let win = WebviewWindowBuilder::new(&app, &label, WebviewUrl::External(blank_url))
        .title(format!("@{username} — Roblox Web Profile (RoLite)"))
        .inner_size(1120.0, 740.0)
        .center()
        .decorations(true)
        .incognito(false)
        .visible(true)
        .focused(true)
        .data_directory(profile_dir)
        .on_navigation(move |url| {
            let scheme = url.scheme().to_ascii_lowercase();
            if scheme == "roblox-player" || scheme == "roblox" {
                let target = extract_target_from_protocol_url(url).unwrap_or_default();
                let ah = app_for_nav.clone();
                tauri::async_runtime::spawn(async move {
                    let st = ah.state::<AppState>();
                    let msg = match launcher::launch_batch(&st, vec![account_id], target).await {
                        Ok(m) => m,
                        Err(e) => format!("Launch blocked: {e}"),
                    };
                    let _ = ah.emit("rolite://tray-action", msg);
                });
                return false;
            }
            is_allowed_browse_url(url)
        })
        .build()
        .map_err(|e| format!("Failed to open web profile: {e}"))?;

    // Inject account's saved `.ROBLOSECURITY` cookie so the profile opens already signed in
    let c = Cookie::build((".ROBLOSECURITY", cookie.to_string()))
        .domain(".roblox.com")
        .path("/")
        .secure(true)
        .http_only(true)
        .build();
    let _ = win.set_cookie(c);

    win.navigate(home_url)
        .map_err(|e| format!("Failed to navigate to Roblox Home: {e}"))?;
    let _ = win.set_focus();

    Ok(format!(
        "Opened persistent web profile for @{}. Clicking Play launches via RoLite (close window anytime to drop browser RAM to 0 MB).",
        username
    ))
}

pub fn close_all_browser_profiles(app: &AppHandle) -> usize {
    let mut closed = 0usize;
    for (label, win) in app.webview_windows() {
        if label.starts_with(BROWSE_PREFIX) {
            let _ = win.destroy();
            closed += 1;
        }
    }
    closed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_place_id_from_roblox_player_protocol_url() {
        let u = Url::parse(
            "roblox-player:1+launchmode:play+gameinfo:TICKET+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2FGame%2FPlaceLauncher.ashx%3Frequest%3DRequestGame%26placeId%3D8737899170",
        )
        .unwrap();
        assert_eq!(
            extract_target_from_protocol_url(&u).as_deref(),
            Some("8737899170")
        );

        let r = Url::parse("roblox://placeId=1818&linkCode=xyz").unwrap();
        assert_eq!(
            extract_target_from_protocol_url(&r).as_deref(),
            Some("https://www.roblox.com/games/1818/game?privateServerLinkCode=xyz")
        );
    }
}
