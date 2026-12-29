# RoLite — Design System ("Obsidian Violet Telemetry")

**Version:** 1.0  
**Aesthetic Direction:** Stealth Telemetry Dark + Signature Violet Purple Accent  
**Target Framework:** React 19 + Tailwind CSS v4 (inside Tauri 2 WebView2)

---

## 1. Design Philosophy & Principles

RoLite's UI is a **low-overhead precision cockpit** designed for managing 5 to 30+ live Roblox processes simultaneously without visual clutter or wasted GPU/RAM cycles.

1. **Precision Over Decoration:** Every pixel earns its place. Near-black obsidian surfaces with crisp `1px` hairline borders let live status pills and RAM bars stand out immediately.
2. **Violet Signal Restraint:** **Electric Violet (`#8B5CF6` / `#A78BFA`)** anchors brand identity, primary actions, active navigation, and the **MAIN Account Hero Strip**. Semantic colors (Emerald, Amber, Rose, Sky) are reserved strictly for live health and telemetry states so anomalies jump off the screen.
3. **Honest Dual-Layer Telemetry:** Numbers never jitter (`tabular-nums`), and RAM bars always show **Physical Working Set** alongside **Virtual Commit Size** so users see both immediate trim savings and true leak pressure.
4. **Zero-Waste GPU Budget:** No heavy `backdrop-filter: blur()` over scrolling lists, no continuous particle/shimmer animations, and all UI transitions pause automatically when the window is unfocused (and vanish completely during Sleep-to-Tray).

---

## 2. Color Token Architecture

All surfaces carry a subtle cool-violet undertone (`hue ~245°–260°`) so the signature violet accent blends harmoniously instead of clashing against flat gray.

### 2.1 Surface & Border Tokens

| Token | Hex / Value | Usage |
|---|---|---|
| `--bg-canvas` | `#08080D` | App window base background, titlebar, deepest wells |
| `--bg-surface` | `#0F0F17` | Left navigation rail, table container, primary cards |
| `--bg-elevated` | `#161622` | Hero cards, popovers, modal surfaces, preset cards |
| `--bg-hover` | `#1E1E2E` | Table row hover, secondary button hover, nav hover |
| `--bg-active` | `#252538` | Selected row, active toggle track, pressed neutral control |
| `--border-subtle` | `rgba(255, 255, 255, 0.06)` | Table row dividers, subtle card seams |
| `--border-default` | `rgba(255, 255, 255, 0.10)` | Card outlines, inputs, secondary buttons |
| `--border-strong` | `rgba(255, 255, 255, 0.16)` | Hover borders, active divider handles |
| `--border-focus` | `rgba(139, 92, 246, 0.60)` | Keyboard focus rings & active inputs |

### 2.2 Esylum Royal Purple Accent Scale

| Token | Hex / Value | Usage |
|---|---|---|
| `--accent-200` | `#DAC2FF` | Esylum Pastel Lavender (`AccentAlt`) — high-contrast violet text on dark badges |
| `--accent-300` | `#B684FF` | Esylum Bright Lilac-Violet (`Accent`) — active nav text, sparkline strokes, icon highlights |
| `--accent-500` | `#8B5CF6` | **Primary Electric Violet** — working-set RAM bar, active switches, brand glow |
| `--accent-600` | `#763EBF` | Esylum Amethyst Action — primary CTA button hover/anchor |
| `--accent-700` | `#582AA2` | Esylum Royal Dock — pressed primary button, deep royal badges |
| `--accent-stroke` | `#7A4AC6` | Esylum Royal Stroke — borders on active presets & MAIN Hero Card |
| `--accent-subtle` | `rgba(139, 92, 246, 0.12)` | Active nav pill fill, ghost commit RAM bar, MAIN badge bg |
| `--accent-glow` | `rgba(182, 132, 255, 0.22)` | Subtle top-edge highlight on MAIN Hero Card & primary CTA |

### 2.3 Text Hierarchy (WCAG AA+ Verified on `#0F0F17`)

| Token | Hex | Contrast on `#0F0F17` | Usage |
|---|---|---|---|
| `--text-primary` | `#F8F4FF` | `17.5:1` | Account names, KPI values, headings (`Esylum TextMain`) |
| `--text-secondary` | `#C0AEE0` | `8.9:1` | Game names, table secondary columns (`Esylum TextMuted`) |
| `--text-muted` | `#7A7294` | `4.5:1` | Table headers, timestamps, disabled labels |
| `--text-on-accent` | `#FFFFFF` | `5.6:1` (on `#763EBF`) | Text inside primary violet buttons |

### 2.4 Semantic Telemetry Palette

| State | Solid Hex | Soft Tint (12%) | Border (28%) | Meaning |
|---|---|---|---|---|
| **Healthy / Live** | `#10B981` (Emerald) | `rgba(16, 185, 129, 0.12)` | `rgba(16, 185, 129, 0.28)` | `In-Game`, healthy headroom, valid cookie |
| **Warning / Active** | `#F59E0B` (Amber) | `rgba(245, 158, 11, 0.12)` | `rgba(245, 158, 11, 0.28)` | `Joining`, `Rejoining`, RAM > 75%, Commit nearing limit |
| **Danger / Panic** | `#E86284` (Esylum Magenta-Rose) | `rgba(232, 98, 132, 0.14)` | `rgba(232, 98, 132, 0.32)` | `Crashed`, `Crash Breaker`, OOM risk, `Stop All` |
| **Trimmed / Eco** | `#38BDF8` (Sky) | `rgba(56, 189, 248, 0.12)` | `rgba(56, 189, 248, 0.28)` | Recently trimmed, EcoQoS active, Sleep-to-Tray indicator |

---

## 3. Typography & Tabular Data Rules

### 3.1 Font Families
- **UI Sans (`--font-sans`):** `'Inter', 'Segoe UI', system-ui, -apple-system, sans-serif`
- **Telemetry Mono (`--font-mono`):** `'JetBrains Mono', 'Cascadia Code', ui-monospace, monospace`

> **Mandatory Rule:** Every live numeric metric (RAM MB/GB, CPU %, FPS, Uptime, Place ID, Job ID, Alt Count) **must** use `--font-mono` with `font-variant-numeric: tabular-nums;` so columns stay laser-aligned during 2-second updates.

### 3.2 Type Scale

| Role | Size / Line-Height | Weight | Tracking | Font | Usage |
|---|---|---|---|---|---|
| **KPI Metric** | `22px / 26px` | `600` | `-0.02em` | Mono | Headroom RAM GB, Active Alt count |
| **Page Title** | `17px / 22px` | `600` | `-0.015em` | Sans | View headers (`Monitor`, `Launch`) |
| **Card Title** | `14px / 20px` | `600` | `-0.01em` | Sans | Preset titles, MAIN Hero account name |
| **Body / Control** | `13px / 18px` | `400–500` | `0` | Sans | Buttons, form labels, descriptions |
| **Dense Table Cell** | `12px / 16px` | `500` | `0` | Sans / Mono | High-density alt telemetry rows |
| **Section / Table Header** | `11px / 14px` | `600` | `+0.06em` | Sans (UPPER) | Column headers, sidebar group labels |
| **Micro Chip / Pill** | `11px / 14px` | `500` | `+0.01em` | Mono | `10fps`, `Eco`, `200×150`, status pills |

---

## 4. Spacing, Layout Shell & Density Tokens

- **Base Grid:** `4px` unit (`4, 8, 12, 16, 20, 24, 32`).
- **Window Dimensions:** Default `1200 × 760 px`, minimum `960 × 620 px`.
- **Frameless Titlebar:** `40px` height (`data-tauri-drag-region`), pinned top.
- **Left Navigation Rail:** `184px` expanded (`56px` icon-only collapsed when width `< 1040px` or toggled).
- **Corner Radii:**
  - Panels / Cards / Modals: `10px` (`--radius-lg`)
  - Buttons / Inputs / Nav Items: `7px` (`--radius-md`)
  - Micro Limit Chips: `5px` (`--radius-sm`)
  - Status Pills / Toggles: `9999px` (`--radius-full`)
- **Table Row Density:** `38px` standard compact row (optionally `32px` ultra-compact in Settings).

---

## 5. Core Component Specifications

### 5.1 Frameless Telemetry Titlebar (`40px`)
- **Left:** Custom geometric violet **RoLite** logo mark (`18×18`) + `RoLite` wordmark + version micro-tag (`v1.0`).
- **Center (Live Telemetry Strip):**
  - System RAM Pill: `RAM 11.4 / 32.0 GB` (dot turns Amber `>75%`, Rose `>88%`).
  - Active Alts Pill: `12 / ~22 ALTS` (violet dot).
- **Right (Quick Actions + Win32 Controls):**
  - `Sleep` Button (moon/tray icon + tooltip `"Sleep to Tray (~12 MB)"`, `Ctrl+Shift+S`).
  - **Hold-to-Confirm `Stop All`** button (Rose outline; holding `1.2s` fills a smooth rose progress bar behind the label to prevent accidental clicks).
  - Native-feel Minimize / Maximize / Close buttons (`Close` triggers Sleep-to-Tray by default).

### 5.2 Pinned Hero Strip (Monitor View Top)
A two-column grid (`grid-template-columns: 1.45fr 1fr; gap: 12px`) pinned above the scrolling alt table:
- **Left Card — System Headroom:**
  - 3 crisp inline telemetry meters: **Physical RAM** (`Working Set`), **Commit / Pagefile**, and **CPU Load**.
  - Segmented **Alt Capacity Bar** showing active alt slots in violet (`#8B5CF6`) against estimated PC headroom.
  - Quick utility cluster: `Trim All`, `Anti-AFK` toggle pill, `Tile Tiny`, `Minimize All`.
- **Right Card — MAIN Account Hero Card:**
  - Signature `3px` left accent bar in violet gradient (`#8B5CF6 → #C084FC`) + subtle top-left radial glow (`--accent-glow`).
  - Displays MAIN avatar/monogram, username, `MAIN · FULL QUALITY` violet badge, active game name, live RAM & CPU, and 1-click `Focus` / `Launch` button.
  - If no MAIN account is running, shows a clean 1-click **"Launch MAIN (Unthrottled)"** state.

### 5.3 Dual-Layer RAM Bar (Signature Telemetry Component)
Displays both **Physical Working Set** and **Virtual Commit Size** inside a single compact `140px–180px` cell so users immediately see how well trimming is working:
- **Track (`6px` height, `#1E1E2E`, `radius: 999px`):** Represents the Commit Watchdog limit (e.g., `2048 MB`).
- **Layer 1 — Commit Ghost Bar:** Semi-transparent violet (`rgba(139, 92, 246, 0.30)`) with a `1px` bright right-edge tick showing total Virtual Commit (e.g., `1,180 MB`). Shifts to Amber tint `> 75%` of watchdog limit, Rose `> 90%`.
- **Layer 2 — Working Set Solid Bar:** Solid bright Violet (`#8B5CF6`) — or Sky (`#38BDF8`) for 3s right after a trim — showing actual Physical RAM resident (e.g., `240 MB`).
- **Inline Label (above or beside bar, Mono `11px`):** **`240 MB`** *(primary)* `/` `1.18 GB` *(muted commit)*.

### 5.4 High-Density Alt Telemetry Table
- **Columns:** `[Checkbox]` | `Account` | `Status` | `Game / Server` | `RAM (WS / Commit)` | `CPU` | `Uptime` | `Limits` | `Actions`
- **Row Anatomy (`38px`):**
  - Subtle `1px` bottom divider (`--border-subtle`).
  - Hover highlights to `--bg-hover` and reveals crisp icon buttons (`Trim`, `Focus`, `Minimize`, `Rejoin`, `Kill`).
  - Limit chips (`10fps`, `Eco`, `200×150`) only render when active, keeping rows scannable.
- **Sticky Selection Bar:** Selecting 1+ rows floats a sleek obsidian-violet bar at the bottom (`4 selected` → `Trim Selected`, `Minimize`, `Rejoin`, `Kill Selected`). `MAIN` is never selected by `Select All`.

### 5.5 Buttons & Controls
- **Primary (`btn-primary`):** Background `#8B5CF6`, hover `#7C3AED`, active `#6D28D9`, text `#FFFFFF`, subtle inner top highlight `inset 0 1px 0 rgba(255,255,255,0.18)`.
- **Secondary (`btn-secondary`):** Background `#161622`, border `1px solid rgba(255,255,255,0.10)`, hover `#1E1E2E`, text `#F4F4F8`.
- **Ghost (`btn-ghost`):** Transparent, hover `rgba(255,255,255,0.06)`, text `#A1A1B5` → `#F4F4F8`.
- **Danger Hold (`btn-danger-hold`):** Background `rgba(244,63,94,0.10)`, border `rgba(244,63,94,0.32)`, text `#FDA4AF`; animated fill sweep `0% → 100%` over `1200ms` while pointer/Enter is held.
- **Preset Selector Cards (`Ultra-Density`, `Balanced`, `MAIN`):** Elevated card with radio indicator, estimated alt capacity badge (e.g., `~22 Alts`), and 3-bullet spec summary; active card gets `1px solid #8B5CF6` + `--accent-subtle` wash.

---

## 6. Screen Blueprints (5 MVP Views)

### 6.1 Monitor (Home — `Ctrl+1`)
```text
+----------------------------------------------------------------------------------+
| [V] RoLite v1.0   | RAM 11.4/32 GB | 12/~22 ALTS |  [Sleep] [Hold: Stop All] -[]X|
+----------+-----------------------------------------------------------------------+
| Monitor* | [ SYSTEM HEADROOM (60%)             ] [ MAIN ACCOUNT HERO (40%)     ] |
| Launch   | [ RAM 36% | Commit 52% | CPU 24%    ] [ | MainAcc  [MAIN · FULL]    ] |
| Accounts | [ ||||||||||||.......... 12/22 Alts ] [ | Pet Sim 99 · 680MB · 8%   ] |
| Perf     | [ Trim All | Anti-AFK: ON | Tile    ] [ | [Focus] [Minimize]        ] |
| Settings +-----------------------------------------------------------------------+
|          | Filter alts...        [All Groups v] [Status v]      [+ Quick Launch] |
|          +-----------------------------------------------------------------------+
|          | [ ] Account     Status     Game       RAM (WS/Com)   CPU  Limits  Act |
|          | [ ] Alt_01     (In-Game)  Pet Sim    [===|---] 210M  1.2% 10f Eco  .. |
|          | [ ] Alt_02     (Trimmed)  Pet Sim    [==|----] 185M  0.9% 10f Eco  .. |
|          | [ ] Alt_03     (Joining)  Pet Sim    [=====|-] 520M  6.4% 10f Eco  .. |
|          | [ ] Alt_04     (Crashed)  Pet Sim    [-------]  0M   0.0% Breaker  .. |
+----------+-----------------------------------------------------------------------+
```

### 6.2 Launch (Play — `Ctrl+2`)
- **Top Target Bar:** Full-width input (`Paste game URL, Place ID, Private Server, or @username...`) with auto-detected target preview pill (Game thumbnail + title + Place ID).
- **Split Workspace:**
  - **Left (60%) — Account & Group Picker:** Quick group tabs, search, `Select All Alts (excl. MAIN)` toggle, per-row current state indicator.
  - **Right (40%) — Launch Configuration & Live Queue:** Server Mode segmented control (`Same Server` / `Private` / `Emptiest`), Preset override dropdown, RAM-Gated Stagger summary (`6s delay + ≥1.2 GB free + auto-trim`), big Violet **`Launch N Accounts (Ctrl+Enter)`** CTA, and live sequential Queue Progress list below.

### 6.3 Accounts (Vault — `Ctrl+3`)
- **Header Bar:** Search, Group filter pills, `Check All Sign-Ins`, `Import Cookies`, and primary violet **`+ Add Account (Ctrl+N)`**.
- **Main Table:** Avatar, Username/Alias, Group tag, `MAIN` star toggle, Cookie Health pill (`Valid` / `Expired` / `Unchecked`), Override indicator, Notes preview.
- **Right Slide-Over Inspector (`340px`):** Opens on row click for editing Alias, Group, `MAIN` status, Per-Account Performance Overrides, Notes, and Reveal/Copy Cookie (protected by vault unlock).

### 6.4 Performance (Low-RAM Engine — `Ctrl+4`)
- **Top Row:** 3 interactive Preset Cards (`Ultra-Density [Recommended]`, `Balanced`, `MAIN Defaults`) showing live PC Capacity Estimates.
- **Fine-Tuning Sections (2-Column Grid):**
  - *Memory & Watchdog:* Periodic trim interval slider, Post-launch trim toggle, Commit Watchdog limit (`MB`) + action, Rolling restart timer (`hrs`).
  - *Render & Window:* FPS cap (`5–360`), Graphics Level (`1–10`), Allowlisted Potato FFlags toggles (No Grass, Low Geometry, Low Texture, Gray Sky), Tiny Window size (`200×150`), Auto-Minimize & Mute on Launch.
  - *CPU & Affinity:* EcoQoS toggle, Adaptive CPU Rate Cap, P-Core reservation for `MAIN`.

### 6.5 Settings (`Ctrl+5`)
- Clean single-column grouped sections with sticky section anchors:
  1. **Sleep-to-Tray & Startup** (Close-to-sleep toggle, start minimized, tray tooltip verbosity)
  2. **Vault Security** (Windows DPAPI silent mode vs. Master Password + Argon2id, idle lock timer)
  3. **Recovery & Anti-AFK** (Auto-rejoin toggle, Crash Breaker threshold, Anti-AFK idle delay & interval)
  4. **Storage & Hotkeys** (Data folder `D:\RoLite\data`, global shortcuts, log viewer)
  5. **About & Attribution** (Version, zero-telemetry guarantee, MIT credit to RoALT)

---

## 7. Motion, Keyboard Shortcuts & Accessibility

### 7.1 Motion Rules
- **Fast & Crisp:** `140ms cubic-bezier(0.16, 1, 0.3, 1)` for hovers, pills, and drawer slides; `220ms` for Dual-Layer RAM bar width transitions.
- **Reduced Motion:** Respects `@media (prefers-reduced-motion: reduce)` and provides an in-app toggle; pauses pulsing status dots when window loses focus.

### 7.2 Keyboard Shortcuts
| Shortcut | Action |
|---|---|
| `Ctrl+1` … `Ctrl+5` | Switch views (`Monitor`, `Launch`, `Accounts`, `Performance`, `Settings`) |
| `Ctrl+N` | Add Account (Ephemeral Roblox Login / Cookie) |
| `Ctrl+Enter` | Execute Launch (on Launch view) |
| `Ctrl+Shift+T` | Trim All Running Clients Now |
| `Ctrl+Shift+S` | Enter Sleep-to-Tray immediately |
| `Ctrl+F` | Focus active view's search/filter input |

---

## 8. Drop-In Tailwind v4 Tokens (`src/styles/tokens.css`)

```css
@import "tailwindcss";

@theme {
  /* Surfaces */
  --color-canvas: #08080D;
  --color-surface: #0F0F17;
  --color-elevated: #161622;
  --color-hover: #1E1E2E;
  --color-active: #252538;

  /* Esylum Royal Purple */
  --color-royal-200: #DAC2FF;
  --color-royal-300: #B684FF;
  --color-royal-500: #8B5CF6;
  --color-royal-600: #763EBF;
  --color-royal-700: #582AA2;
  --color-royal-stroke: #7A4AC6;

  /* Text */
  --color-ink-primary: #F8F4FF;
  --color-ink-secondary: #C0AEE0;
  --color-ink-muted: #7A7294;

  /* Semantic Telemetry */
  --color-status-ok: #10B981;
  --color-status-warn: #F59E0B;
  --color-status-danger: #E86284;
  --color-status-info: #38BDF8;

  /* Typography */
  --font-sans: "Inter", "Segoe UI", system-ui, -apple-system, sans-serif;
  --font-mono: "JetBrains Mono", "Cascadia Code", ui-monospace, monospace;

  /* Radii */
  --radius-sm: 5px;
  --radius-md: 7px;
  --radius-lg: 10px;
}

:root {
  color-scheme: dark;
  --border-subtle: rgba(255, 255, 255, 0.06);
  --border-default: rgba(255, 255, 255, 0.10);
  --border-strong: rgba(255, 255, 255, 0.16);
  --border-focus: rgba(139, 92, 246, 0.60);
  --accent-subtle: rgba(139, 92, 246, 0.12);
  --accent-glow: rgba(139, 92, 246, 0.22);
}

.tabular {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}
```
