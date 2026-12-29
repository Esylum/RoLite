# RoLite — Product Requirements Document (PRD)

**Version:** 1.0 (Draft for Review)  
**Target Platform:** Windows 10 (1809+) / Windows 11 (x64)  
**Workspace Root:** `D:\RoLite`  
**Stack:** Tauri 2 (Rust backend + React 19 / TypeScript / Tailwind CSS v4) with Sleep-to-Tray architecture  
**Reference & Inspiration:** [`inspectsoftware/RoALT`](https://github.com/inspectsoftware/RoALT) (MIT License)

---

## 1. Product Vision & Problem Statement

### 1.1 The Problem
Running many Roblox accounts simultaneously on a single Windows PC hits two compounding bottlenecks:
1. **Launcher Overhead:** Electron-based or permanently resident WebView launchers consume 100–400 MB of RAM and continuous GPU/CPU cycles (especially when rendering 30–60 FPS live client video previews), stealing memory that could otherwise host another Roblox client.
2. **Client Density & Launch Spikes:** Unthrottled Roblox instances allocate 600 MB–1.5 GB+ of RAM each, render at full resolution/60 FPS even while farming in the background, leak virtual commit memory over multi-hour sessions, and cause OOM crashes when 10–30+ clients boot simultaneously.

### 1.2 The Vision
**RoLite** is a local-only, ultra-low-RAM Windows Roblox multi-instance launcher and account manager built for **maximum concurrent alt density** while keeping a user's **MAIN** account completely smooth and unthrottled.

RoLite attacks both halves of the memory problem:
- **Zero-Waste Launcher:** A sharp, modern React/Tailwind telemetry UI when open, and a **Sleep-to-Tray** architecture that **destroys the WebView2 renderer completely** when minimized or closed to tray—leaving only a **~10–15 MB pure Rust daemon** running in the background.
- **Aggressive, Safe Client Optimization:** Non-intrusive Windows OS controls (working-set trimming, EcoQoS/Efficiency Mode, Job Object CPU caps, core affinity, tiny windows, muted audio) paired with temporary official Roblox config/FFlag tuning and a **RAM-Gated Staggered Batch Launcher** that prevents startup OOM spikes.

---

## 2. Quantitative Performance & Resource Budgets

| Metric | Target Budget | Notes |
|---|---|---|
| **Launcher Active UI RAM** | `≤ 90 MB` | Tauri 2 + lean React 19 UI; no continuous 60 FPS video capture by default |
| **Launcher Sleep-to-Tray RAM** | `≤ 15–20 MB` | WebView2 window destroyed; pure Rust watchdog + Win32 tray icon only |
| **Per-Alt Trimmed Working Set** | `~150–350 MB` | Game-dependent; achieved via `EmptyWorkingSet`, 10 FPS cap, tiny window, potato FFlags |
| **Virtual Commit Awareness** | Monitored per-PID | Trimming moves idle pages to pagefile; **Commit Watchdog** + rolling restarts handle long-term leaks |
| **Cold Startup Time** | `< 1.0 s` | From executable launch to interactive Monitor view (DPAPI silent unlock) |
| **Wake-from-Tray Latency** | `< 400 ms` | Recreating WebView2 window and hydrating live instance state from Rust memory |
| **Telemetry Poll Overhead** | `< 0.5% CPU` | 2-second sampling interval while UI is active; slowed to lightweight watchdog-only ticks in Sleep-to-Tray |

> **Engineering Honesty Note (Working Set vs. Commit Size):**  
> Windows `EmptyWorkingSet` dramatically lowers a client's **Physical Working Set** (resident RAM), allowing far more clients to coexist in physical memory, while **Virtual Commit Size** remains backed by the Windows pagefile and slowly climbs during long runs. RoLite exposes **both** metrics side-by-side (Dual-Layer RAM Bar), warns when Windows Commit Charge approaches the system pagefile limit, and uses a configurable **Commit Watchdog** to cleanly restart leaking alts.

---

## 3. System Architecture & Sleep-to-Tray Lifecycle

### 3.1 High-Level Architecture

```mermaid
flowchart LR
    UI["React 19 + Tailwind v4 UI<br/>(Destroyed in Sleep-to-Tray)"]
    IPC["Tauri 2 Typed IPC<br/>(ts-rs bindings + events)"]
    TRAY["tray_daemon<br/>Win32 Tray + Quick Actions"]
    VAULT["vault<br/>DPAPI · Argon2id · AES-256-GCM"]
    API["roblox_api<br/>Auth Tickets · CSRF · Rate Limits"]
    LAUNCH["launcher<br/>Target Parser · RAM-Gated Queue · Config Restore"]
    LOWRAM["low_ram_engine<br/>EmptyWorkingSet · EcoQoS · Job CPU · Affinity"]
    INST["instances<br/>PID Tracker · Log Watch · Rejoin · Anti-AFK"]
    DB[("SQLite<br/>rolite.db")]
    RBX["RobloxPlayerBeta.exe<br/>(1..N Clients)"]
    NET(("*.roblox.com<br/>*.rbxcdn.com"))

    UI <--> IPC
    IPC --> VAULT
    IPC --> LAUNCH
    IPC --> LOWRAM
    IPC --> INST
    TRAY --> LOWRAM
    TRAY --> INST
    VAULT --> DB
    LAUNCH --> API
    LAUNCH --> LOWRAM
    LAUNCH --> RBX
    INST -- "PID + _Player_ logs" --> RBX
    LOWRAM -- "Job Objects / Win32 API" --> RBX
    API --> NET
```

### 3.2 Sleep-to-Tray State Machine
Unlike typical tray apps that merely call `window.hide()` (keeping WebView2 + Chromium renderer processes resident at 80–150 MB), RoLite implements true renderer teardown:

1. **`ACTIVE` (Dashboard Open):** Main WebView2 window exists; 2-second telemetry events stream from Rust to React.
2. **`SLEEPING` (Sleep-to-Tray):** Triggered via the Titlebar Sleep button, `Ctrl+Shift+S`, or closing (`X`) when "Close to Sleep-to-Tray" is enabled:
   - Rust explicitly **destroys** the WebView2 window (`window.destroy()`).
   - UI event streaming pauses; Rust daemon remains resident at `~10–15 MB` running the mutex holder, log watcher, auto-rejoin loop, periodic RAM trimmer, commit watchdog, and Anti-AFK.
   - Clicking the tray icon or pressing the global show hotkey recreates the WebView2 window in `< 400 ms` and hydrates state immediately from Rust's in-memory tracker.
3. **`GRACEFUL_EXIT` (Quit):** Triggered explicitly via Tray → `Quit RoLite` (or `Ctrl+Q`):
   - Restores any pending temporary Roblox config files (`GlobalBasicSettings_13.xml`, `ClientAppSettings.json`).
   - Detaches Job Object CPU caps cleanly (optionally prompting whether to leave running Roblox clients alive or close all).

**Tray Quick-Action Menu (Usable Without Waking WebView2):**
- `Open RoLite` (shows active count & RAM in tooltip, e.g., `RoLite — 12 Alts · 3.4 GB WS`)
- `Trim All RAM Now`
- `Toggle Anti-AFK` (checked state)
- `Window Tools` → `Tile All`, `Tile Tiny`, `Minimize All`, `Restore All`
- `Stop All Clients` (panic kill)
- `Quit RoLite`

### 3.3 Safety & Compliance Boundaries
RoLite strictly avoids modified-client or memory-tampering behavior:
- **Never** injects DLLs, hooks DirectX/Vulkan, or patches `RobloxPlayerBeta.exe`.
- **Never** requests `PROCESS_VM_READ` or `PROCESS_VM_WRITE` on Roblox processes.
- Opens short-lived process handles verified against `(PID, CreationTime)` with minimum rights only:
  - `PROCESS_QUERY_LIMITED_INFORMATION` (CPU/RAM telemetry)
  - `PROCESS_SET_QUOTA` (working-set trim)
  - `PROCESS_SET_INFORMATION` (EcoQoS / affinity / priority)
  - `PROCESS_DUP_HANDLE` (strictly opt-in, only when user clicks **Take Over** on a pre-existing Roblox instance)
  - Windows Job Object handles for CPU rate caps.
- **Atomic Config Restoration:** Before launching an alt with custom FPS/graphics/FFlags, RoLite backs up Roblox's `GlobalBasicSettings_13.xml` and allowlisted `ClientSettings\ClientAppSettings.json`, writes the temporary values, and restores the original files immediately once the client reads them (plus crash-recovery restoration on next RoLite startup if power was lost).

---

## 4. Functional Requirements (MVP v1 — 5 Pillars)

### Pillar 1: Core Multi-Instance & RAM-Gated Staggered Batch Launch (`FR-1`)

| ID | Requirement | Acceptance Criteria |
|---|---|---|
| `FR-1.1` | **Multi-Instance Singleton Ownership** | Acquires Roblox's singleton mutex before launching so multiple `RobloxPlayerBeta.exe` processes run concurrently. Isolates shared local login files during launch so clients cannot sign each other out. |
| `FR-1.2` | **Existing Roblox Conflict Handling** | If Roblox is already running when RoLite starts, displays a non-blocking banner offering **Close Existing Roblox** or **Take Over** (closes only the singleton handle). |
| `FR-1.3` | **Universal Target Parser** | Accepts pasted game URLs, Place IDs, `roblox://` URIs, Job IDs, Private Server links, `roblox.com/share` links, or `@username`/profile links and resolves them cleanly using the selected account's cookie. |
| `FR-1.4` | **Server Routing Modes** | Supports launching a batch into: (a) **Same Server** (*Pick Roomiest* or *Follow First*), (b) **Private Server**, (c) **Emptiest Public Server**, or (d) **Spread Across Servers**. |
| `FR-1.5` | **RAM-Gated Staggered Queue** | Launches batch accounts sequentially, gating each next launch on **both** a configurable stagger delay (default `6s`) **and** available physical RAM headroom (default `≥ 1.2 GB` free). Once a newly launched client initializes/enters game, RoLite immediately executes a post-load working-set trim before starting the next alt. |
| `FR-1.6` | **Queue Controls** | Displays live per-account launch progress (`Queued` → `Auth Ticket` → `Booting` → `Trimmed` → `In-Game` / `Failed`), supports one-click **Cancel Queue** and **Retry Failed**. |

### Pillar 2: Aggressive Low-RAM Performance Engine (`FR-2`)

| ID | Requirement | Acceptance Criteria |
|---|---|---|
| `FR-2.1` | **3 Built-In Presets** | Ships with **Ultra-Density (Max Alts)**, **Balanced**, and **MAIN (Full Quality)** presets. Users see exact setting diffs before applying. |
| `FR-2.2` | **Ultra-Density Profile Defaults** | `10 FPS` cap (configurable `5–360`), Graphics Quality `1`, allowlisted potato FFlags (no grass, low geometry/texture detail, minimal MSAA), tiny window `200×150` + auto-minimize on load, mute audio on launch, EcoQoS ON, adaptive CPU cap, periodic working-set trim every `3 min`, Commit Watchdog auto-restart at `1.8 GB`. |
| `FR-2.3` | **MAIN Account Protection** | Accounts marked `MAIN` default to **Full Quality** (zero throttling, native graphics/FPS), are excluded from Select-All batch actions, and can be pinned to priority/P-cores while alts are restricted to secondary/E-cores. |
| `FR-2.4` | **Override Precedence** | Settings resolve deterministically: `Per-Launch Override > Per-Account Override > Group Default > Global Preset`. |
| `FR-2.5` | **Working-Set Trimmer** | Uses `EmptyWorkingSet` / `SetProcessWorkingSetSizeEx` on a configurable schedule, on post-launch settle, on idle growth trigger, and on manual click (`Trim` per-row or `Trim All`). Logs before/after MB savings. |
| `FR-2.6` | **CPU & Power Throttling** | Applies Windows **EcoQoS** (`ProcessPowerThrottling`), **Job Object CPU Rate Caps** (`JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP`), and **Core Affinity** masks per client without touching client memory. |
| `FR-2.7` | **Commit Watchdog & Rolling Restart** | Monitors each alt's private commit size; if commit exceeds the configured limit (e.g. `1.8 GB`) for 30s, cleanly closes and relaunches the alt (respecting Crash Breaker). Optional rolling timer restarts alts every `N` hours (never touches `MAIN` or focused client). |
| `FR-2.8` | **PC Capacity Estimator** | Reads total/free physical RAM, Windows Commit Limit (pagefile), logical CPU count, and GPU VRAM to estimate how many alts fit per preset (`e.g. ~22 Alts on Ultra-Density`) before launching. |

### Pillar 3: Encrypted Account Vault & Account Management (`FR-3`)

| ID | Requirement | Acceptance Criteria |
|---|---|---|
| `FR-3.1` | **Envelope-Encrypted Local Vault** | Stores cookies encrypted with **AES-256-GCM** (row-bound AAD) using a random data key wrapped by **Windows DPAPI** by default (opens seamlessly on the user's Windows account). |
| `FR-3.2` | **Optional Master Password** | Users can opt into a Master Password (derived via **Argon2id**) with configurable idle auto-lock and lock-on-Windows-lock. UI never receives raw cookies unless explicitly revealed. |
| `FR-3.3` | **Ephemeral Roblox Login Window** | Clicking **Add Account → Sign In** opens Roblox's official login page in an isolated temporary WebView2 profile (supports 2FA/passkeys). Upon capturing `.ROBLOSECURITY`, the window closes and its browser profile is wiped immediately. |
| `FR-3.4` | **Single & Bulk Cookie Import** | Supports pasting one `.ROBLOSECURITY` cookie or bulk `cookie` / `username:cookie` lines; validates each against `users.roblox.com` before saving and reports invalid/expired entries. |
| `FR-3.5` | **Groups, Notes & Health Checks** | Organize accounts into color-tagged Groups (with group-level performance defaults), aliases, notes, favorites, and `MAIN` flag. One-click **Check Sign-Ins** validates cookies and refreshes username/avatar cache. |
| `FR-3.6` | **Clipboard Hygiene** | Copying a cookie marks it excluded from Windows Clipboard History and automatically clears the clipboard after 30 seconds. |

### Pillar 4: Recovery, Auto-Rejoin, Anti-AFK & Crash Breaker (`FR-4`)

| ID | Requirement | Acceptance Criteria |
|---|---|---|
| `FR-4.1` | **Log Binding & Disconnect Detection** | Binds each launched client to its `_Player_` log file via `browsertrackerid` / PID / creation time; parses Job ID, in-game state, and disconnect reason (`Kicked`, `Idle`, `Connection Lost`, `Server Shutdown`, `Crash`). |
| `FR-4.2` | **Auto-Rejoin & Crash Breaker** | Automatically rejoins the same target when a client disconnects or crashes unintentionally (never rejoins manual user closes). Includes exponential backoff and a **Crash Breaker** (default: halts retries after `3` failures in `10 min` and flags the row). |
| `FR-4.3` | **Opt-In Idle Anti-AFK** | Off by default. Activates only after system mouse/keyboard idle `> 15s`. Cycles through opted-in clients every ~15 minutes, briefly focuses each window, sends a benign `F13` keystroke, and restores minimized state immediately. Halts instantaneously on any user input. |
| `FR-4.4` | **Panic Stop All** | Hold-to-confirm (`1.2s`) button in the Titlebar, Tray action, and optional global hotkey immediately terminates all tracked Roblox processes and cancels all pending queue/rejoin timers. |

### Pillar 5: Hybrid Live Resource Monitor (`FR-5`)

| ID | Requirement | Acceptance Criteria |
|---|---|---|
| `FR-5.1` | **Pinned Hero Strip (Headroom + MAIN)** | Top pinned bar displays System Headroom (Physical RAM, Commit/Pagefile usage with warning state, CPU %, Active/Max capacity gauge) alongside a dedicated **MAIN Account Hero Card** (status, game, RAM/CPU, 1-click Focus/Launch). |
| `FR-5.2` | **High-Density Alt Telemetry Table** | Compact `38px` rows sampled every `2s` showing Account, Group, Status Pill, Game/Server, **Dual-Layer RAM Bar** (Working Set solid vs. Commit ghost), CPU %, Uptime, active limit chips (`10fps`, `Eco`, `200×150`), and inline actions (`Trim`, `Focus`, `Minimize`, `Rejoin`, `Kill`). |
| `FR-5.3` | **Bulk Selection & Window Tools** | Multi-select checkboxes (excluding `MAIN` by default) + batch toolbar for `Trim Selected`, `Minimize`, `Tile Tiny`, `Tile Grid`, `Restore`, and `Close Selected`. |

---

## 5. Security, Privacy & Non-Functional Requirements

- **Zero Telemetry & Local-Only:** RoLite makes **zero** analytics pings and has no RoLite cloud account. Outbound network calls are strictly restricted to `*.roblox.com` and `*.rbxcdn.com`.
- **Secret Redaction:** Cookies, auth tickets, and custom launch arguments are stripped from all diagnostic logs and error messages; memory holding decrypted secrets is zeroized after use (`zeroize` crate).
- **Process Re-Adoption:** If RoLite restarts while Roblox clients are still running, the tracker scans active `RobloxPlayerBeta.exe` PIDs and `_Player_` logs to re-adopt tracked instances seamlessly.
- **Portable-First Storage:** All user data, vault DB, and rotating logs live cleanly under `D:\RoLite\data\` by default (configurable in Settings).

---

## 6. Data Model & Portable Directory Layout

### 6.1 SQLite Schema (`rolite.db`)
- `accounts`: `id`, `roblox_user_id`, `username`, `display_name`, `alias`, `notes`, `encrypted_cookie` (BLOB), `nonce` (BLOB), `group_id`, `is_main`, `is_favorite`, `perf_override_json`, `cookie_status`, `last_checked_at`, `created_at`
- `groups`: `id`, `name`, `color_hex`, `perf_defaults_json`, `sort_order`
- `performance_profiles`: `id`, `name`, `is_builtin`, `fps_cap`, `graphics_level`, `fflags_json`, `window_w`, `window_h`, `auto_minimize`, `mute_audio`, `eco_qos`, `cpu_cap_pct`, `affinity_mask`, `trim_interval_sec`, `commit_limit_mb`, `rolling_restart_hrs`
- `favorites`: `id`, `name`, `target_raw`, `place_id`, `server_mode`, `account_ids_json`, `group_ids_json`, `preset_id`
- `instance_history`: `id`, `account_id`, `place_id`, `job_id`, `started_at`, `ended_at`, `end_reason`, `peak_ws_mb`, `peak_commit_mb`
- `app_settings`: `key`, `value_json`

### 6.2 Workspace Layout (`D:\RoLite`)
```text
D:\RoLite\
├─ docs\
│  ├─ PRD.md
│  ├─ DESIGN_SYSTEM.md
│  └─ design-system-preview.html
├─ src\                        # React 19 + TypeScript + Tailwind CSS v4 frontend
│  ├─ styles\tokens.css        # Obsidian Violet Telemetry design tokens
│  ├─ bindings\                # ts-rs generated IPC types
│  ├─ components\              # Shared DS primitives (DualRamBar, HoldButton, etc.)
│  └─ features\                # monitor/, launch/, accounts/, performance/, settings/
├─ src-tauri\                  # Rust 2024 backend
│  └─ src\
│     ├─ commands\             # Tauri IPC handlers
│     ├─ vault\                # DPAPI, Argon2id, AES-256-GCM
│     ├─ roblox_api\           # Typed Roblox HTTP client + CSRF + rate limiter
│     ├─ launcher\             # Target parser, URI builder, RAM-gated queue, config restore
│     ├─ low_ram_engine\       # Working-set trim, EcoQoS, Job Objects, affinity, estimator
│     ├─ instances\            # Tracker, multi-instance mutex, logwatch, rejoin, anti-AFK
│     ├─ tray\                 # Sleep-to-Tray lifecycle & Win32 tray menu
│     └─ storage\              # SQLite + migrations
└─ data\                       # Portable runtime data (gitignored: rolite.db, logs/, cache/)
```

---

## 7. Out of Scope for v1 (v2 Backlog)

To keep v1 razor-sharp and ultra-lean, the following features are explicitly deferred to v2:
- Live Windows.Graphics.Capture (WGC) 30–60 FPS video previews (high VRAM cost)
- Discord webhook alerts & Rich Presence
- Remote phone/web relay dashboard
- Bloxstrap-style asset modpacks
- Scheduled timetable automation
- Rolimons RAP / limiteds valuation

---

## 8. Phased Implementation Roadmap

| Milestone | Scope | Exit Criteria |
|---|---|---|
| **M0 — Scaffolding & DS** | Initialize Tauri 2 + React 19 + Tailwind v4 in `D:\RoLite`; wire `tokens.css`, custom frameless titlebar, left rail, and Sleep-to-Tray lifecycle. | App builds cleanly, opens in `< 1s`, destroys WebView2 on tray sleep and drops to `≤ 20 MB` RAM. |
| **M1 — Vault & Accounts** | SQLite migrations, DPAPI + AES-256-GCM vault, optional Master Password, Ephemeral Roblox Login WebView, single/bulk cookie import, Groups, MAIN flag. | Accounts add, validate, encrypt/decrypt, and lock cleanly; zero cookies in logs or UI state. |
| **M2 — Multi-Instance & Launch** | Singleton mutex, Roblox auth-ticket URI launcher, target parser, Same/Private/Emptiest routing, RAM-Gated Staggered Queue. | 5+ alts launch sequentially into the same or private server without signing each other out. |
| **M3 — Low-RAM Engine** | 3 presets, atomic `GlobalBasicSettings_13.xml` & allowlisted FFlag swap/restore, `EmptyWorkingSet` trimmer, EcoQoS, Job Object CPU caps, tiny windows, Commit Watchdog, Capacity Estimator. | Measurable Working Set reduction per alt; original Roblox settings reliably restored on launch & exit. |
| **M4 — Recovery & Hybrid Monitor** | `_Player_` log watcher, Auto-Rejoin + Crash Breaker, idle-only `F13` Anti-AFK, Hybrid Monitor view (Headroom + MAIN Hero Strip + Dual-Layer RAM Table), Panic Stop All. | Simulated disconnect triggers auto-rejoin; 3 rapid failures trip Crash Breaker; Stop All halts all clients. |
| **M5 — Stress Test & Packaging** | 10–20+ alt stress test, memory leak audit on RoLite itself, keyboard shortcuts, NSIS/portable build packaging. | Zero RoLite RAM creep over 4h run; clean Windows installer & portable zip. |

---

## 9. Attribution & License

- **License:** MIT License.
- **Attribution:** RoLite's safe non-memory-modifying multi-instance patterns, DPAPI/AES-256-GCM envelope vault design, and Windows Job Object/working-set throttling architecture are inspired by **[RoALT (`inspectsoftware/RoALT`)](https://github.com/inspectsoftware/RoALT)**, used under the MIT License. RoLite is an independent project and is not affiliated with or endorsed by Roblox Corporation.
