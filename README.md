# RoLite (`v0.4.3`)

**Ultra-low-RAM Windows multi-instance Roblox launcher & account manager** by **Esylum Interactives** (inspired by [`inspectsoftware/RoALT`](https://github.com/inspectsoftware/RoALT), MIT license).

RoLite runs multiple official Roblox Player accounts side-by-side on a single Windows PC using an isolated runtime copy, OS-level Working-Set RAM caps, EcoQoS/CPU/IO throttling, encrypted local account storage, and a **Sleep-to-Tray** daemon (~10–20 MB idle).

> **Safety & Boundaries:** RoLite **never** injects DLLs, patches `RobloxPlayerBeta.exe`, or reads game memory (`PROCESS_VM_READ`/`PROCESS_VM_WRITE`). It only uses official Roblox auth-ticket URIs and standard Windows OS scheduling/quota APIs.

---

## Download (Pre-built Release)

Grab the latest ready-to-run package from [**GitHub Releases**](https://github.com/Esylum/RoLite/releases/latest):

1. Download **`RoLite-v0.4.3.zip`** from the latest release.
2. Extract it to a permanent folder (for example, `D:\RoLite` or `C:\Tools\RoLite`).
3. Double-click **`RoLite.exe`** (if Windows SmartScreen pops up, click **More info → Run anyway**).

> Do **not** run `RoLite.exe` directly from inside the zip — extract first so it can create its portable `data\` folder beside itself.

---

## Interface Preview

*(Preview screenshots use synthetic demo accounts — no real user data.)*

### Monitor — Live Telemetry, RAM Caps & Grid Tiler
![RoLite Monitor](docs/screenshots/01-monitor.png)

### Launch — App Mode (No Link) & Batch Queue
![RoLite Launch](docs/screenshots/02-launch.png)

### Accounts — Encrypted DPAPI Vault & Web Profiles
![RoLite Accounts](docs/screenshots/03-accounts.png)

### Performance — Presets & Hard RAM Press Cap
![RoLite Performance](docs/screenshots/04-performance.png)

### Settings — Sleep-to-Tray, Portable Storage & Shortcuts
![RoLite Settings](docs/screenshots/05-settings.png)

---

## Portability (Other Devices)

Yes — **RoLite works on other Windows 10/11 64-bit PCs.**

- **Portable data folder:** If `D:\RoLite` exists, RoLite stores data in `D:\RoLite\data\`. On any other PC or folder, it automatically stores everything in a `data\` folder **right next to `RoLite.exe`**.
- **No coding tools required to run:** Just unzip the archive and double-click `RoLite.exe`.
- **Accounts are device-bound for security:** Saved sessions are encrypted with **Windows DPAPI** + **AES-256-GCM**. You cannot copy `data\` to another PC to transfer cookies — sign in fresh on each device.
- **Not supported:** macOS, Linux, or Windows ARM/32-bit (depends on Win32 APIs and official Windows Roblox Player).

### System Requirements
- **OS:** Windows 10 (64-bit, 1903+) or Windows 11 (64-bit)
- **Roblox Player:** Official Roblox Player installed (`%LOCALAPPDATA%\Roblox\Versions\...`)
- **WebView2 Runtime:** Pre-installed on Windows 11 and most Windows 10 PCs (if missing, install [Microsoft Edge WebView2 Evergreen Bootstrapper](https://developer.microsoft.com/en-us/microsoft-edge/webview2/))
- **Disk Space:** ~15 MB for RoLite + space for one mirrored copy of the current Roblox version inside `data\roblox_runtime\` (auto-prunes old versions on update)
- **RAM:** 8 GB minimum; 16 GB+ recommended for running many alts

---

## Quick Start (Ready-to-Run)

1. Extract this zip to a permanent folder (for example, `D:\RoLite` or `C:\Tools\RoLite`).
2. Double-click **`RoLite.exe`**.
   - If Windows SmartScreen appears (the binary is unsigned), click **More info → Run anyway**.
3. Open **Accounts** (`Ctrl+3`) and add accounts using:
   - **In-App Login:** Opens a WebView2 Roblox sign-in window and stores the session automatically once login returns `200 OK` (stays open through captchas, 2FA, or moderation notices).
   - **Import Cookies:** Paste `.ROBLOSECURITY` tokens (one per line, supports `username:cookie` or raw cookie).
   - **Web Profile (optional):** Opens a persistent per-account browser profile in `data\profiles\acc_<userId>\` where clicking **Play** launches through RoLite. Close the browser window anytime to drop browser RAM back to 0 MB.
4. *(Optional)* Mark your real account as **`MAIN`** so it is excluded from Select-All, RAM caps, and throttling.
5. Open **Launch** (`Ctrl+2`):
   - **App Mode (No Link):** Leave the target box blank to launch straight into Roblox Home.
   - **Game / Private Server:** Paste a Place ID, `roblox.com/games/...` URL, `privateServerLinkCode` URL, or `roblox://` link.
   - Select accounts and click **Launch** (`Ctrl+Enter`).

---

## Using OG Roblox & RoLite Together (Launch Order)

Roblox allows only one window by default via `ROBLOX_singletonEvent`. To run your untouched **OG Roblox** alongside RoLite alts:

1. **Start RoLite first** (it grabs `ROBLOX_singletonEvent` & `ROBLOX_singletonMutex` immediately; you can click **Sleep** to keep it in the tray).
2. **Open OG Roblox from your Desktop shortcut** — it stays **100% isolated** from RoLite's RAM caps, EcoQoS, potato FFlags, and `GlobalBasicSettings_13.xml` changes.
3. **Launch alts inside RoLite** — non-MAIN alts launch from the isolated runtime copy in `data\roblox_runtime\<version>\` and use potato FFlags only inside that folder.

> If you opened OG Roblox *before* RoLite, you'll see an amber **Multi-Instance Blocked** banner. Click **Close Existing Roblox & Activate**, or close OG Roblox first, start RoLite, and reopen OG Roblox.

> **Credential lock note:** While RoLite alts are running, RoLite snapshots and locks `%LOCALAPPDATA%\Roblox\LocalStorage\RobloxCookies.dat` and `appStorage.json` so alts cannot overwrite your OG login. Open OG Roblox *before* launching alts (or mark your real account as `MAIN` inside RoLite) so it doesn't hit the lock.

---

## Recommended RAM Press Caps & Presets

RoLite applies Windows' `SetProcessWorkingSetSizeEx` hard Working-Set ceiling + `EmptyWorkingSet` **only to non-MAIN RoLite-tracked alts** after a 20-second startup grace period (shown as an amber **`Auto-cap in Xs`** badge on the Monitor tab).

| Use Case | RAM Press Cap | Preset | Notes |
|---|---|---|---|
| Pure AFK / minimized farming | `60M` – `120M` | **Ultra-Density** (`20%` CPU cap + potato FFlags) | Lowest physical RAM; heavy movement will stutter |
| Light / watching 2–4 alts | `200M` – `500M` | **Balanced** (`35%` CPU cap) | Much smoother frame pacing |
| Smooth playable alt | `750M` or `Off` | **Balanced** / **Main-Full** | No Working-Set paging stutter |

> **Physical RAM vs. Commit:** The hard cap limits *physical RAM (Working Set)* in Task Manager. Overflow data moves into Windows Memory Compression and the SSD pagefile (`Commit` stays higher). A lower cap saves physical RAM for more instances, while a higher cap eliminates paging stutter.

---

## Key Controls & Shortcuts

| Shortcut / Control | Action |
|---|---|
| `Ctrl+1` .. `Ctrl+5` | Switch views (**Monitor**, **Launch**, **Accounts**, **Performance**, **Settings**) |
| `Ctrl+Enter` | Launch selected batch (in Launch view) |
| **Sleep** / Close (`X`) | Destroys the WebView2 UI renderer and keeps the ~10–20 MB Rust tray daemon running (configurable in **Settings**) |
| **Hold: Stop All** | Press-and-hold safety button to gracefully close all tracked RoLite clients (`WM_CLOSE` + ghost tray sweep) |
| **Grid Tiler** | Tile tracked alt windows into `2×2`, `3×2`, `3×3`, `4×2`, `Tiny` (`260×180`), `Restore`, or `Min All` |
| **Anti-AFK** | Optional benign `F13` `SendInput` pulse every 10 minutes (runs only while you have been idle `>= 15s`, targeting only RoLite-tracked PIDs) |
| **Press RAM Now / Pulse** | Immediately re-press/trim all non-MAIN RoLite alts |

---

## Troubleshooting

- **Amber "Multi-Instance Blocked" banner:** Another Roblox window (or a previous crashed `RobloxPlayerBeta.exe`) already holds `ROBLOX_singletonEvent`. Close it or click **Close Existing Roblox & Activate**.
- **Alt is stuttering:** `60M`–`120M` is meant for idle/minimized AFK. Switch to **`300M`**, **`500M`**, **`750M`**, or **`Off`** in **Monitor** or **Performance** (and try the **Balanced** preset).
- **First alt launch takes a few extra seconds:** RoLite copies your current official Roblox version folder once into `data\roblox_runtime\<version>\` so OG Roblox stays untouched. Later launches reuse it instantly.
- **Window blank / won't open on a new PC:** Install Microsoft Edge WebView2 Runtime and ensure Windows isn't blocking `RoLite.exe` from the extracted folder.
- **Login returns HTTP 403 / Moderation notice:** Complete the captcha, 2FA, or warning acknowledgement inside the opened login window; RoLite waits until Roblox returns `200 OK`.
- **Ghost Roblox tray icon after force close:** Use **Hold: Stop All** or single-row close inside RoLite (it sends `WM_CLOSE` first and sweeps stale tray icons automatically).
- **Do not run from inside the `.zip`:** Extract the archive first so `RoLite.exe` can create its portable `data\` folder beside itself.

---

## Building from Source (Developers)

### Prerequisites
- [Node.js](https://nodejs.org/) 20+ (`npm`)
- [Rust](https://rustup.rs/) (MSVC toolchain) + **Visual Studio Build Tools** ("Desktop development with C++")
- Windows 10/11 SDK

### Commands
In **PowerShell** (use `npm.cmd` if PowerShell blocks `npm.ps1`):

```powershell
# Install frontend dependencies
npm.cmd install

# Run in development mode
npm.cmd run tauri dev

# Run Rust unit tests
Set-Location .\src-tauri
cargo test
Set-Location ..

# Type-check & build frontend only
npm.cmd run build

# Build standalone release executable (required for Tauri custom-protocol!)
npm.cmd run tauri build -- --no-bundle
```

The compiled standalone executable is written to:
`src-tauri\target\release\rolite.exe`

Copy it to the project root as `RoLite.exe` (keep the repo folder clean without committing `data\`).

> **Important:** Always build with `npm.cmd run tauri build -- --no-bundle` rather than plain `cargo build --release`, so Tauri bundles the frontend using the `custom-protocol` feature (otherwise opening `RoLite.exe` shows `localhost refused to connect`).

---

## Project Structure

```text
RoLite/
├── RoLite.exe                  # Pre-built standalone Windows x64 GUI binary (v0.4.3)
├── README.md                   # This user & developer guide
├── docs/
│   ├── PRD.md                  # Product requirements document
│   ├── DESIGN_SYSTEM.md        # Obsidian × Esylum Royal Purple design system spec
│   └── design-system-preview.html
├── src/                        # React 19 + TypeScript + Tailwind CSS v4 frontend
│   ├── components/             # Titlebar, LeftRail, DualRamBar, HoldPanicButton
│   ├── features/               # Monitor, Launch, Accounts, Performance, Settings
│   ├── lib/tauri.ts            # Typed Tauri IPC wrappers
│   └── styles/tokens.css       # Design system tokens
└── src-tauri/                  # Tauri 2 Rust backend
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── icons/                  # App & tray icons
    └── src/
        ├── lib.rs              # App entry, WebView2 data pin, IPC registration
        ├── state.rs            # Shared AppState & portable data directory resolver
        ├── vault.rs            # Windows DPAPI + AES-256-GCM cookie vault
        ├── storage.rs          # Bundled SQLite DB (accounts, groups, logs, settings)
        ├── roblox_api.rs       # Auth tickets, CSRF retry, validation & rotation
        ├── login_webview.rs    # Isolated async WebView2 sign-in window
        ├── browser_profile.rs  # Persistent per-account web profiles (Play intercept)
        ├── launcher.rs         # Multi-instance mutexes, credential lock, batch launch
        ├── low_ram.rs          # Isolated D:/portable runtime, FFlags, RAM Press, tiling
        ├── anti_afk.rs         # Idle-only benign F13 SendInput daemon
        ├── telemetry.rs        # Win32 RAM/CPU/Commit sampling & capacity estimator
        ├── tray.rs             # True Sleep-to-Tray WebView2 teardown & tray menu
        └── commands.rs         # Tauri command handlers
```

*(Runtime folder `data\`, `node_modules\`, `dist\`, and `src-tauri\target\` are intentionally excluded from the distributable zip.)*

---

## Privacy & License

- **No telemetry, no external servers:** RoLite only communicates directly with official `*.roblox.com` endpoints using your own saved sessions.
- **No personal data included:** This package does **not** include any `data\` folder, database, vault key, or saved Roblox cookies.
- **License:** MIT (referencing [`inspectsoftware/RoALT`](https://github.com/inspectsoftware/RoALT)).
