# Olympus Roadmap — MVP Met, Building the Complete Training App

> **Vision:** _A training app you own._ A free, offline-first, privacy-minded TUI that connects to any modern smart trainer over the standard Bluetooth Fitness Machine Service, executes workouts with perfect ERG resistance, and writes a Garmin-valid `.fit` you can drop into Garmin Connect → Strava. No video worlds, no MMO server, no social feed — just perfect workouts.

**Current version:** `1.1.0` (`App::version_static()` · `src/app.rs`) · dashed toward `1.2.0`

**MVP promise — met.** Fresh install → pair trainer → pick a workout → ride ERG with live Braille graphs and pause/skip/nudge/hold → finish with a Save/Discard summary → a FIT lands in `data/.fit` that Garmin/Strava accept → the ride shows up in local history + stats. Strava PKCE auto-upload with offline retry queue lands in `1.1.0`. No JSON hand-editing, no restart on a Bluetooth hiccup.

This roadmap was cut 2026-09-04 after a competitive pass against the dominant ride apps (Strava / Rouvy / TrainerRoad / Zwift / Garmin's Tacx Training). Phases 0–6 shipped on 2026-09-08 (1.0 MVP). Phases 7–12 shipped by 2026-09-30 (1.1.0: Strava auto-upload, release pipeline, native packages, setup wizards, theme palettes). Everything below is post-MVP.

---

## 0. Competitive Positioning

| Competitor                 | What they are best at                       | What Olympus does **not** try to replicate                                                                            |
| -------------------------- | ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| **Strava**                 | Social feed, segments, 135 M users          | Social graph, clubs, segments hosting. Olympus _exports to_ Strava; it doesn't host.                                  |
| **Rouvy**                  | 1 300+ real-video AR routes                 | Video / AR overlay. Terminal Braille cannot compete.                                                                  |
| **Garmin / Tacx Training** | Deep Garmin-ecosystem integration           | Locked to Garmin/Tacx world. Olympus speaks open FTMS to any trainer, stays offline-first.                            |
| **TrainerRoad / Zwift**    | Adaptive AI, 3 000 workouts, virtual worlds | Full AI coaching, MMO racing. Olympus ships a deterministic `best20×0.95` FTP heuristic and integrates _out_ via FIT. |

**Olympus wins on:** precision ERG (`SetTargetPower` + `ramp_target` FTMS `0x03/0x2AD9`, `src/ble.rs`), accurate NP/IF/TSS/kJ (`src/math.rs`), `rusqlite` + per-second `samples` retro-analytics (`src/data.rs`), headless `tokio` + RPi-in-garage, zero subscription, terminal-native, inclusive hardware requirements.

---

## 1. Shipped — 1.0 MVP (Phases 0–6)

| Phase   | Delivered | Headline                                                                                                                                                                                                                                                                        |
| ------- | --------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **0–2** | `3ef2f08` | Correctness, ride control, BLE. FIT `total_calories` from avg pwr + `start` from first sample; `ensure_data_dirs()` on boot; `--help`/`--version` CLI; `+/-` ±5 W ERG nudge, `n`/`p` skip/prev step, `e` ERG↔hold; BLE Settings `Scan` button, `ramp_target` 2–3 s linear ramp. |
| **3**   | `9180f34` | History & Stats. Sessions drill-down (Braille power(t) replay); Stats: weekly TSS bars, PR curve `1m/5m/20m`, volume — from local SQLite.                                                                                                                                       |
| **4**   | `7f71b0b` | Content & FTP. 4 curated workouts; Workouts list shows `TSS \| duration`; summary prompt `best20×0.95 → Update FTP?`.                                                                                                                                                           |
| **5**   | `67f5165` | Export (manual). Summary hint `FIT ready at data/.fit/ride_*.fit — drag to Garmin Connect`.                                                                                                                                                                                     |
| **6**   | `d8f76a1` | Polish & release. `?` keybind help overlay; tag `v1.0.0`.                                                                                                                                                                                                                       |

Tests: **96 passing**, clippy baseline **18 pre-existing warnings**.

---

## 2. Shipped — 1.1 (Phases 7–12)

| Phase  | Delivered | Headline                                                                                                                                                                                                                                   |
| ------ | --------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **7**  | —         | Docs = source of truth. ROADMAP/README compacted; function-first references; anti-drift rule.                                                                                                                                              |
| **8**  | —         | Trust the numbers. Pause-proof TSS/stats; honest `ELEV/GRAD`; no made-up data (simulated BLE removed).                                                                                                                                     |
| **9**  | —         | HR strap merge. Dual-peripheral BT (trainer + strap); strap-priority HR merge; `classify()` heuristics.                                                                                                                                    |
| **10** | —         | FTP ramp test + first-ride onboarding. `ramp_test.zwo`, `is_ramp_test`, `ftp_estimate()` (0.75 × best60 for ramp, best20×0.95 otherwise), onboarding hint gated by `has_ride_history`.                                                     |
| **11** | —         | Distribution & installation. Release pipeline (`package-release.sh`), native Linux packages (`package-native.sh` deb/rpm/arch), setup wizards (`install.sh` + `install.ps1`), per-OS Bluetooth notes, version gate `1.1.0` + tag `v1.1.0`. |
| **12** | —         | Auto-upload to Strava. PKCE OAuth, token + refresh persisted (`data/user/strava.json`, gitignored), FIT multipart upload on Save, offline queue with boot retry, `strava-auth` helper binary.                                              |

Tests: **96 passing**, clippy clean.

---

## 3. Build Plan — Post-MVP Phases 13–17

### Phase 13 — Ride data safety (crash recovery)

Today the entire ride lives in memory until you hit **Save**. A crash, power cut, or PC sleep mid-ride loses everything.

- [ ] Periodic disk checkpoint: write in-progress FIT + SQLite row every N minutes / M samples
- [ ] On boot, detect incomplete ride and offer to resume or discard
- [ ] Temp file renamed on explicit Save; never clobber edited data

### Phase 14 — Personal parameters (CdA, wheel circumference, etc.)

The rider profile (`data/user/profile.json`) currently holds username/weight/height/FTP/max_hr. Add a settings tab for physical / equipment constants:

- [x] `settings.json`: `wheel_circumference_m` (default 2.096) + preferences (`erg_step_w`, `auto_upload_strava`, `confirm_quit`); `crr`, `cda`, `drafting_factor` still TODO
- [x] `ble.rs` wheel speed uses `user_data.wheel_circumference_m` instead of hardcoded `2.096`
- [x] Settings → Parameters tab: list each parameter with +/- nudge, defaults documented (wheel circumference; ERG step in Preferences)

### Phase 15 — Training depth (workout creator, plans, adherence)

- [ ] In-app workout creator (TUI table builder with FTP-zoned preview + live start ships; still TODO: write `data/workouts/name.zwo`)
- [ ] Plans / weekly calendar reusing `samples` + TSS; `load`/`fatigue` schema columns → fitness/freshness chart
- [ ] Interval-adherence score (Rouvy-execution style); power-curve history + season compare
- [ ] Each sub-item ships with tests + doc checkbox (Phase 7 rule)

### Phase 16 — Triathlon suite

- [ ] DSML / DRML parsers/writers (Draconis Swimming / Running Markup Languages, XML-based)
- [ ] Week/Month/Block/Year-plan structs, hierarchical structure
- [ ] Automatic plan generation from raw data
- [ ] Each sub-item ships with tests + doc checkbox

### Phase 17 — Final polish

- [x] Color palette selector (Appearance tab in Settings — `PaletteName` enum + `settings.json`)
- [x] Devices screen: live trainer/HR-strap status + discovered-device list with re-scan; global `6` shortcut
- [x] Settings → Preferences wired to real behaviour (ERG step, Strava auto-upload, quit confirm)
- [x] Help/quit overlays honour the selected theme; `?` reference is two-column and current (Devices, Preferences, configured ERG step)
- [x] Settings → System summary (build, ride defaults, Strava queue, storage paths)
- [ ] Big-ticket UI pass (next): main-menu/control-panel enrichment + layout
- [x] Customizable control panel layout (power-focus / HR-focus / balanced presets; Preferences row 1)
- [ ] Speed/cadence sensor support (BLE CPS/CSC as fallback when trainer doesn't broadcast wheel revs)

## Revision 2 - 2027 and beyond ->

### Phase 1 - Advanced retroanalysis, M.O.N.S., and more

---

## 4. Tracked, Not Built

- **GPX / SIM gradient mode** — needs GPX parsing, gradient→watts physics, Braille elevation profile. ERG stays default; `ELEV/GRAD` show `--`.
- **Adaptive AI / Plan Builder full moat** — the deterministic `best20×0.95` FTP heuristic is the shipped 80 %; ML/plan-generation needs weeks of history and stays beyond.
- **Mobile / companion app** — terminal-only product; a companion is a different product.
- **Multi-user / profiles** — single `profile.json` is fine for 1.0.
- **Garmin Connect direct upload** — no public API; Strava path in Phase 12.

---

## 5. Dropped Entirely — Do Not Build

- **3D / video / AR worlds** (Zwift 12 worlds, Rouvy 1 300 videos) — terminal Braille cannot compete.
- **MMO racing / live opponents / drafting** — needs server, physics, anti-cheat; Olympus integrates _out_ via FIT.
- **Social feed / kudos / clubs / segments hosting** — Strava's network effect; Olympus uploads _to_ Strava, never hosts.
- **Subscription / marketplace** — contradicts the local SQLite + git-tracked `profile.json` + RPi-garage promise.

---

## 6. Risks & Mitigations

- **BT flake on Linux BlueZ** (single peripheral) → `Scan` button + heartbeat + honest idle panel. Phase 9 adds a second peripheral — grow cautiously, keep single-trainer ERG until stable.
- **FIT rejected by Garmin** → `fitparser` round-trip tests (extend to assert `total_calories` + `start`); Phase 12 asserts on the upload API response.
- **TSS inflation when paused** → Phase 8 pins the exclusion as a test.
- **Stats perf on thousands of samples** → `LIMIT` + indexed `samples.session_id` (live); Phase 15 reuses pre-aggregated `fit_sessions`.
- **Strava OAuth token exposure** → token file gitignored, least-privilege scopes, refresh-token rotation, never in logs.
- **Roadmap drift** → Phase 7 rule: same-commit doc updates + grep-verify shipped claims before writing.

---

## 7. How to Use This Roadmap

- Issues/PRs reference a Phase (e.g. `Phase 14: Personal parameters`).
- MVP (1.0 + 1.1) is shipped; Phases 13–17 target `1.2.0` and beyond.
- When a Phase lands, update `docs/README.md` Feature Status **in the same commit** and bump the version string at `App::version_static()`.

_Last updated: 2026-09-30 · Owner: @amundgaard · Status: MVP (1.1.0) shipped · Phases 0–12 done · Post-MVP Phases 13–17 planned_
