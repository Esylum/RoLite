use crate::vault::Vault;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupInfo {
    pub id: i64,
    pub name: String,
    pub color_hex: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub id: i64,
    pub roblox_user_id: i64,
    pub username: String,
    pub display_name: String,
    pub alias: String,
    pub notes: String,
    pub avatar_url: String,
    pub group_id: Option<i64>,
    pub is_main: bool,
    pub cookie_status: String,
    pub last_checked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchLogEntry {
    pub id: i64,
    pub account_id: i64,
    pub username: String,
    pub launch_mode: String,
    pub target_raw: String,
    pub place_id: Option<i64>,
    pub pid: Option<u32>,
    pub status: String,
    pub launched_at: String,
}

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(data_dir).map_err(|e| format!("create data dir: {e}"))?;
        let db_path = data_dir.join("rolite.db");
        let conn = Connection::open(&db_path).map_err(|e| format!("open sqlite: {e}"))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS groups (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT UNIQUE NOT NULL,
                color_hex TEXT NOT NULL DEFAULT '#8B5CF6',
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS accounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                roblox_user_id INTEGER UNIQUE NOT NULL,
                username TEXT NOT NULL,
                display_name TEXT NOT NULL,
                alias TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                avatar_url TEXT NOT NULL DEFAULT '',
                encrypted_cookie BLOB NOT NULL,
                nonce BLOB NOT NULL,
                group_id INTEGER REFERENCES groups(id) ON DELETE SET NULL,
                is_main INTEGER NOT NULL DEFAULT 0,
                cookie_status TEXT NOT NULL DEFAULT 'valid',
                last_checked_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS launch_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                account_id INTEGER NOT NULL,
                username TEXT NOT NULL,
                launch_mode TEXT NOT NULL,
                target_raw TEXT NOT NULL,
                place_id INTEGER,
                pid INTEGER,
                status TEXT NOT NULL,
                launched_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| format!("init schema: {e}"))?;

        // Seed default group if none exist
        let group_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM groups", [], |r| r.get(0))
            .unwrap_or(0);
        if group_count == 0 {
            let _ = conn.execute(
                "INSERT INTO groups (name, color_hex, sort_order) VALUES (?1, ?2, 0)",
                params!["Alts", "#8B5CF6"],
            );
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| format!("save setting: {e}"))?;
        Ok(())
    }

    pub fn list_groups(&self) -> Result<Vec<GroupInfo>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, color_hex, sort_order FROM groups ORDER BY sort_order ASC, id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(GroupInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color_hex: r.get(2)?,
                    sort_order: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn create_group(&self, name: &str, color_hex: &str) -> Result<GroupInfo, String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Group name cannot be empty".to_string());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let next_order: i64 = conn
            .query_row("SELECT COALESCE(MAX(sort_order), -1) + 1 FROM groups", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        conn.execute(
            "INSERT INTO groups (name, color_hex, sort_order) VALUES (?1, ?2, ?3)",
            params![clean, color_hex, next_order],
        )
        .map_err(|e| format!("create group: {e}"))?;
        let id = conn.last_insert_rowid();
        Ok(GroupInfo {
            id,
            name: clean.to_string(),
            color_hex: color_hex.to_string(),
            sort_order: next_order,
        })
    }

    pub fn upsert_account(
        &self,
        vault: &Vault,
        roblox_user_id: i64,
        username: &str,
        display_name: &str,
        avatar_url: &str,
        cookie: &str,
        group_id: Option<i64>,
    ) -> Result<AccountSummary, String> {
        let aad = format!("rbx_user:{roblox_user_id}");
        let (ct, nonce) = vault.encrypt_cookie(&aad, cookie)?;
        let now = Utc::now().to_rfc3339();

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let default_gid: Option<i64> = group_id.or_else(|| {
            conn.query_row("SELECT id FROM groups ORDER BY sort_order ASC, id ASC LIMIT 1", [], |r| r.get(0))
                .optional()
                .ok()
                .flatten()
        });

        conn.execute(
            "INSERT INTO accounts (
                roblox_user_id, username, display_name, avatar_url,
                encrypted_cookie, nonce, group_id, cookie_status,
                last_checked_at, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'valid', ?8, ?8, ?8)
            ON CONFLICT(roblox_user_id) DO UPDATE SET
                username = excluded.username,
                display_name = excluded.display_name,
                avatar_url = CASE WHEN excluded.avatar_url != '' THEN excluded.avatar_url ELSE accounts.avatar_url END,
                encrypted_cookie = excluded.encrypted_cookie,
                nonce = excluded.nonce,
                cookie_status = 'valid',
                last_checked_at = excluded.last_checked_at,
                updated_at = excluded.updated_at",
            params![
                roblox_user_id,
                username,
                display_name,
                avatar_url,
                ct,
                nonce,
                default_gid,
                now
            ],
        )
        .map_err(|e| format!("upsert account: {e}"))?;

        let summary = conn
            .query_row(
                "SELECT id, roblox_user_id, username, display_name, alias, notes, avatar_url,
                        group_id, is_main, cookie_status, last_checked_at, created_at
                 FROM accounts WHERE roblox_user_id = ?1",
                params![roblox_user_id],
                row_to_account_summary,
            )
            .map_err(|e| format!("fetch upserted account: {e}"))?;

        Ok(summary)
    }

    pub fn list_accounts(&self) -> Result<Vec<AccountSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, roblox_user_id, username, display_name, alias, notes, avatar_url,
                        group_id, is_main, cookie_status, last_checked_at, created_at
                 FROM accounts
                 ORDER BY is_main DESC, id ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], row_to_account_summary)
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn get_account_summary(&self, account_id: i64) -> Result<AccountSummary, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT id, roblox_user_id, username, display_name, alias, notes, avatar_url,
                    group_id, is_main, cookie_status, last_checked_at, created_at
             FROM accounts WHERE id = ?1",
            params![account_id],
            row_to_account_summary,
        )
        .map_err(|e| format!("account not found: {e}"))
    }

    pub fn get_account_cookie(
        &self,
        vault: &Vault,
        account_id: i64,
    ) -> Result<(i64, Zeroizing<String>), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let (rbx_id, ct, nonce): (i64, Vec<u8>, Vec<u8>) = conn
            .query_row(
                "SELECT roblox_user_id, encrypted_cookie, nonce FROM accounts WHERE id = ?1",
                params![account_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| format!("account not found: {e}"))?;
        let aad = format!("rbx_user:{rbx_id}");
        let cookie = vault.decrypt_cookie(&aad, &ct, &nonce)?;
        Ok((rbx_id, cookie))
    }

    pub fn update_account_cookie(
        &self,
        vault: &Vault,
        account_id: i64,
        roblox_user_id: i64,
        new_cookie: &str,
    ) -> Result<(), String> {
        let aad = format!("rbx_user:{roblox_user_id}");
        let (ct, nonce) = vault.encrypt_cookie(&aad, new_cookie)?;
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE accounts SET encrypted_cookie = ?1, nonce = ?2, cookie_status = 'valid',
             last_checked_at = ?3, updated_at = ?3 WHERE id = ?4",
            params![ct, nonce, now, account_id],
        )
        .map_err(|e| format!("rotate cookie: {e}"))?;
        Ok(())
    }

    pub fn update_cookie_status(
        &self,
        account_id: i64,
        status: &str,
        username: Option<&str>,
        display_name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE accounts SET
                cookie_status = ?1,
                username = COALESCE(?2, username),
                display_name = COALESCE(?3, display_name),
                avatar_url = CASE WHEN ?4 IS NOT NULL AND ?4 != '' THEN ?4 ELSE avatar_url END,
                last_checked_at = ?5,
                updated_at = ?5
             WHERE id = ?6",
            params![status, username, display_name, avatar_url, now, account_id],
        )
        .map_err(|e| format!("update status: {e}"))?;
        Ok(())
    }

    pub fn update_account_meta(
        &self,
        account_id: i64,
        alias: &str,
        notes: &str,
        group_id: Option<i64>,
    ) -> Result<AccountSummary, String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE accounts SET alias = ?1, notes = ?2, group_id = ?3, updated_at = ?4 WHERE id = ?5",
            params![alias.trim(), notes.trim(), group_id, now, account_id],
        )
        .map_err(|e| format!("update meta: {e}"))?;
        drop(conn);
        self.get_account_summary(account_id)
    }

    pub fn set_main_account(&self, account_id: i64, is_main: bool) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if is_main {
            conn.execute("UPDATE accounts SET is_main = 0", [])
                .map_err(|e| e.to_string())?;
        }
        conn.execute(
            "UPDATE accounts SET is_main = ?1, updated_at = ?2 WHERE id = ?3",
            params![if is_main { 1 } else { 0 }, now, account_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_account(&self, account_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![account_id])
            .map_err(|e| format!("delete account: {e}"))?;
        Ok(())
    }

    pub fn record_launch_log(
        &self,
        account_id: i64,
        username: &str,
        launch_mode: &str,
        target_raw: &str,
        place_id: Option<i64>,
        pid: Option<u32>,
        status: &str,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO launch_logs (account_id, username, launch_mode, target_raw, place_id, pid, status, launched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                account_id,
                username,
                launch_mode,
                target_raw,
                place_id,
                pid.map(|p| p as i64),
                status,
                now
            ],
        )
        .map_err(|e| format!("insert launch_log: {e}"))?;
        // Keep newest 200 log entries
        let _ = conn.execute(
            "DELETE FROM launch_logs WHERE id NOT IN (SELECT id FROM launch_logs ORDER BY id DESC LIMIT 200)",
            [],
        );
        Ok(())
    }

    pub fn list_launch_logs(&self, limit: i64) -> Result<Vec<LaunchLogEntry>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, account_id, username, launch_mode, target_raw, place_id, pid, status, launched_at
                 FROM launch_logs ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![limit.clamp(1, 200)], |r| {
                let pid_opt: Option<i64> = r.get(6)?;
                Ok(LaunchLogEntry {
                    id: r.get(0)?,
                    account_id: r.get(1)?,
                    username: r.get(2)?,
                    launch_mode: r.get(3)?,
                    target_raw: r.get(4)?,
                    place_id: r.get(5)?,
                    pid: pid_opt.map(|p| p as u32),
                    status: r.get(7)?,
                    launched_at: r.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }
}

fn row_to_account_summary(r: &rusqlite::Row<'_>) -> rusqlite::Result<AccountSummary> {
    let is_main_i: i64 = r.get(8)?;
    Ok(AccountSummary {
        id: r.get(0)?,
        roblox_user_id: r.get(1)?,
        username: r.get(2)?,
        display_name: r.get(3)?,
        alias: r.get(4)?,
        notes: r.get(5)?,
        avatar_url: r.get(6)?,
        group_id: r.get(7)?,
        is_main: is_main_i != 0,
        cookie_status: r.get(9)?,
        last_checked_at: r.get(10)?,
        created_at: r.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_persists_accounts_main_and_logs_across_reopen() {
        let dir = std::env::temp_dir().join(format!("rolite_db_test_{}", uuid::Uuid::new_v4()));
        let vault = Vault::open_or_create(&dir).expect("vault");

        {
            let db = Storage::open(&dir).expect("db open");
            let acc = db
                .upsert_account(&vault, 4242, "TestAlt", "Test Alt", "", "COOKIE_VAL_1", None)
                .expect("upsert");
            db.set_main_account(acc.id, true).expect("set main");
            db.record_launch_log(acc.id, "TestAlt", "app", "", None, Some(1234), "launched")
                .expect("log");
        }

        // Reopen database to prove persistence across close/reopen
        let db2 = Storage::open(&dir).expect("db reopen");
        let list = db2.list_accounts().expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].username, "TestAlt");
        assert!(list[0].is_main);

        let (_, cookie) = db2
            .get_account_cookie(&vault, list[0].id)
            .expect("decrypt cookie");
        assert_eq!(&*cookie, "COOKIE_VAL_1");

        let logs = db2.list_launch_logs(10).expect("logs");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].launch_mode, "app");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
