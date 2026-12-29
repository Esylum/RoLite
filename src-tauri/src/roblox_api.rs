use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, COOKIE, ORIGIN, REFERER, SET_COOKIE, USER_AGENT,
};
use serde::Deserialize;
use std::fmt;
use std::time::Duration;
use zeroize::Zeroizing;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36";
pub const COOKIE_PREFIX: &str = "_|WARNING:-DO-NOT-SHARE-THIS.";

#[derive(Debug, Clone)]
pub struct ValidatedAccount {
    pub roblox_user_id: i64,
    pub username: String,
    pub display_name: String,
    pub avatar_url: String,
    pub rotated_cookie: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ValidateError {
    ChallengeOrModerated(String),
    InvalidCookie(String),
    Other(String),
}

impl fmt::Display for ValidateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidateError::ChallengeOrModerated(s)
            | ValidateError::InvalidCookie(s)
            | ValidateError::Other(s) => write!(f, "{s}"),
        }
    }
}

#[derive(Deserialize)]
struct AuthenticatedUserResp {
    id: i64,
    name: String,
    #[serde(rename = "displayName")]
    display_name: String,
}

#[derive(Deserialize)]
struct ThumbResp {
    data: Vec<ThumbItem>,
}

#[derive(Deserialize)]
struct ThumbItem {
    #[serde(rename = "imageUrl")]
    image_url: Option<String>,
}

pub fn build_http_client() -> reqwest::Client {
    let mut headers = HeaderMap::new();
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/json, text/plain, */*"),
    );

    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .user_agent(UA)
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client")
}

pub fn extract_rotated_cookie(headers: &HeaderMap) -> Option<String> {
    let mut best: Option<String> = None;
    for val in headers.get_all(SET_COOKIE) {
        if let Ok(s) = val.to_str() {
            let mut parts = s.split(';');
            let Some(first) = parts.next() else {
                continue;
            };
            let Some(raw_val) = first.trim().strip_prefix(".ROBLOSECURITY=") else {
                continue;
            };
            let token = raw_val.trim();
            let deleted = !token.starts_with(COOKIE_PREFIX)
                || token.len() > 8192
                || !token.bytes().all(|b| b.is_ascii_graphic())
                || parts.any(|attr| {
                    let a = attr.trim().to_ascii_lowercase();
                    a == "max-age=0"
                        || a.starts_with("max-age=-")
                        || (a.starts_with("expires=") && a.contains("1970"))
                });
            if !deleted {
                best = Some(token.to_string());
            }
        }
    }
    best
}

pub fn parse_roblox_error_message(body: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let entry = v
        .get("errors")
        .and_then(|e| e.get(0))
        .unwrap_or(&v);
    entry
        .get("message")
        .and_then(|m| m.as_str())
        .map(|s| s.to_string())
}

pub async fn validate_cookie(
    client: &reqwest::Client,
    cookie: &str,
) -> Result<ValidatedAccount, ValidateError> {
    let clean = cookie.trim();
    if clean.is_empty() {
        return Err(ValidateError::InvalidCookie("Empty cookie".to_string()));
    }

    let mut csrf: Option<String> = None;
    let mut rotated: Option<String> = None;

    for attempt in 0..2 {
        let mut req = client
            .get("https://users.roblox.com/v1/users/authenticated")
            .header(COOKIE, format!(".ROBLOSECURITY={clean}"))
            .header(USER_AGENT, UA);

        if let Some(ref tok) = csrf {
            req = req.header("x-csrf-token", tok);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| ValidateError::Other(format!("Roblox network error: {e}")))?;

        let status = resp.status();
        let headers = resp.headers().clone();
        if let Some(rot) = extract_rotated_cookie(&headers) {
            rotated = Some(rot);
        }

        // Retry once if Roblox returns a CSRF 403 without a challenge header
        if status.as_u16() == 403
            && attempt == 0
            && !headers.contains_key("rblx-challenge-id")
        {
            if let Some(tok) = headers.get("x-csrf-token").and_then(|v| v.to_str().ok()) {
                csrf = Some(tok.to_string());
                continue;
            }
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ValidateError::Other(format!("Failed reading Roblox response: {e}")))?;

        if status.is_success() {
            let user: AuthenticatedUserResp = serde_json::from_slice(&bytes).map_err(|e| {
                ValidateError::Other(format!("Invalid Roblox user response: {e}"))
            })?;

            let avatar_url = fetch_avatar_headshot(client, user.id)
                .await
                .unwrap_or_default();

            return Ok(ValidatedAccount {
                roblox_user_id: user.id,
                username: user.name,
                display_name: user.display_name,
                avatar_url,
                rotated_cookie: rotated,
            });
        }

        let rbx_msg = parse_roblox_error_message(&bytes);

        if status.as_u16() == 401 {
            let detail = rbx_msg
                .map(|m| format!(": {m}"))
                .unwrap_or_default();
            return Err(ValidateError::InvalidCookie(format!(
                "Cookie invalid or expired (HTTP 401{detail})"
            )));
        }

        if status.as_u16() == 403 {
            if let Some(ch_type) = headers
                .get("rblx-challenge-type")
                .and_then(|v| v.to_str().ok())
            {
                return Err(ValidateError::ChallengeOrModerated(format!(
                    "Roblox verification required ({ch_type}) — complete it in the open sign-in window."
                )));
            }
            if headers.contains_key("rblx-challenge-id") {
                return Err(ValidateError::ChallengeOrModerated(
                    "Roblox security challenge required — complete it in the open sign-in window."
                        .to_string(),
                ));
            }
            if let Some(msg) = rbx_msg {
                if msg.eq_ignore_ascii_case("User is moderated") {
                    return Err(ValidateError::ChallengeOrModerated(
                        "Account has a Roblox warning/moderation notice — accept or reactivate it in the open sign-in window."
                            .to_string(),
                    ));
                }
                return Err(ValidateError::ChallengeOrModerated(format!(
                    "Roblox returned HTTP 403 ({msg}) — finish any prompt in the sign-in window."
                )));
            }
            return Err(ValidateError::ChallengeOrModerated(
                "Roblox returned HTTP 403 — finish any verification or warning in the sign-in window."
                    .to_string(),
            ));
        }

        return Err(ValidateError::Other(format!(
            "Roblox validation failed (HTTP {})",
            status.as_u16()
        )));
    }

    Err(ValidateError::Other(
        "Roblox validation failed after CSRF retry".to_string(),
    ))
}

async fn fetch_avatar_headshot(client: &reqwest::Client, user_id: i64) -> Option<String> {
    let url = format!(
        "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={user_id}&size=150x150&format=Png&isCircular=false"
    );
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed: ThumbResp = resp.json().await.ok()?;
    parsed.data.into_iter().next().and_then(|d| d.image_url)
}

pub async fn fetch_auth_ticket(
    client: &reqwest::Client,
    cookie: &str,
) -> Result<(Zeroizing<String>, Option<String>), String> {
    let cookie_header = format!(".ROBLOSECURITY={}", cookie.trim());

    let assertion_body = match client
        .get("https://auth.roblox.com/v1/client-assertion/")
        .header(COOKIE, &cookie_header)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r
            .json::<serde_json::Value>()
            .await
            .unwrap_or_else(|_| serde_json::json!({})),
        _ => serde_json::json!({}),
    };

    let mut csrf: Option<String> = None;
    let mut rotated_cookie: Option<String> = None;

    for attempt in 0..2 {
        let mut req = client
            .post("https://auth.roblox.com/v1/authentication-ticket/")
            .header(COOKIE, &cookie_header)
            .header(REFERER, HeaderValue::from_static("https://www.roblox.com/"))
            .header(ORIGIN, HeaderValue::from_static("https://www.roblox.com"))
            .header("RBX-For-Gameauth", HeaderValue::from_static("true"))
            .json(&assertion_body);

        if let Some(ref token) = csrf {
            req = req.header("x-csrf-token", token);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Auth ticket request failed: {e}"))?;

        if let Some(rot) = extract_rotated_cookie(resp.headers()) {
            rotated_cookie = Some(rot);
        }

        if resp.status().as_u16() == 403 && attempt == 0 {
            if let Some(tok) = resp
                .headers()
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
            {
                csrf = Some(tok.to_string());
                continue;
            }
        }

        if !resp.status().is_success() {
            return Err(format!(
                "Failed to mint Roblox auth ticket (HTTP {}). Re-check account sign-in.",
                resp.status().as_u16()
            ));
        }

        let ticket = resp
            .headers()
            .get("rbx-authentication-ticket")
            .and_then(|v| v.to_str().ok())
            .filter(|s| !s.is_empty())
            .map(|s| Zeroizing::new(s.to_string()))
            .ok_or_else(|| "Roblox did not return rbx-authentication-ticket header".to_string())?;

        return Ok((ticket, rotated_cookie));
    }

    Err("Failed to obtain CSRF token for Roblox auth ticket".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_roblox_error_body() {
        let body = br#"{"errors":[{"code":0,"message":"User is moderated"}]}"#;
        assert_eq!(
            parse_roblox_error_message(body).as_deref(),
            Some("User is moderated")
        );
    }

    #[test]
    fn rotated_cookie_ignores_deleted_and_accepts_valid() {
        let mut h = HeaderMap::new();
        h.append(
            SET_COOKIE,
            HeaderValue::from_static(".ROBLOSECURITY=deleted; Max-Age=0; Path=/"),
        );
        assert!(extract_rotated_cookie(&h).is_none());

        h.append(
            SET_COOKIE,
            HeaderValue::from_static(
                ".ROBLOSECURITY=_|WARNING:-DO-NOT-SHARE-THIS.--REAL_TOKEN_123; Path=/; HttpOnly",
            ),
        );
        assert_eq!(
            extract_rotated_cookie(&h).as_deref(),
            Some("_|WARNING:-DO-NOT-SHARE-THIS.--REAL_TOKEN_123")
        );
    }
}
