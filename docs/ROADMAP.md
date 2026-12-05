# Olympus Roadmap — 1.0 Shipped, dashed toward the Complete Training App

> **Vision:** _A training app you own._ A free, offline-first, privacy-minded TUI that connects to any modern smart trainer over the standard Bluetooth Fitness Machine Service, executes workouts with perfect ERG resistance, and writes a Garmin-valid `.fit` you can drop into Garmin Connect → Strava. No video worlds, no MMO server, no social feed — just perfect workouts.

**Current version:** `1.1.0` (`App::version_static()` · `src/app.rs`) · dashed toward `1.2.0`
**1.0 MVP promise — met.** Fresh install → pair trainer → pick a workout → ride ERG with live Braille graphs and pause/skip/nudge/hold → finish with a Save/Discard summary → a FIT lands in `data/.fit` that Garmin/Strava accept → the ride shows up in local history + stats. No JSON hand-editing, no restart on a Bluetooth hiccup. **1.1 adds Strava PKCE auto-upload with offline queue.**

This roadmap was cut 2026-09-04 after a competitive pass against the dominant ride apps (Strava / Rouvy / TrainerRoad / Zwift / Garmin's Tacx Training). Phases 0–6 shipped on 2026-09-08; the "complete training app" gap work is tracked here as Phases 7–14.

---

## 0. Competitive Positioning

| Competitor                 | What they are best at                                              | What Olympus does **not** try to replicate                                                                            |
| -------------------------- | ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------- |
| **Strava**                 | Social feed, segments, 135 M users                                 | Social graph, clubs, segments hosting. Olympus _exports to_ Strava; it doesn't host.                                  |
| **Rouvy**                  | 1 300+ real-video AR routes                                        | Video / AR overlay. Terminal Braille cannot compete.                                                                  |
| **Garmin / Tacx Training** | Deep Garmin-ecosystem integration (Garmin Connect + Tacx trainers) | Locked to the Garmin/Tacx world. Olympus speaks the open FTMS standard to any trainer and stays offline.              |
| **TrainerRoad / Zwift**    | Adaptive AI, 3 000 workouts, virtual worlds                        | Full AI coaching, MMO racing. Olympus ships a deterministic `best20×0.95` FTP heuristic and integrates _out_ via FIT. |

**Olympus wins on:** precision ERG (`SetTargetPower` + `ramp_target` FTMS `0x03/0x2AD9`, `src/ble.rs`), accurate NP/IF/TSS/kJ (`src/math.rs`), `rusqlite` + per-second `samples` retro-analytics (`src/data.rs`), headless `tokio` + RPi-in-garage, zero subscription, terminal-native, and inclusive hardware requirements.

---

## 1. Shipped — 1.0 · Phases 0–6

| Phase                                     | Delivered in | Headline                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| ----------------------------------------- | ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **0–2 — Correctness, ride control, BLE.** | `3ef2f08`    | FIT `total_calories` from avg pwr + `start` from first sample; `env_logger::init()`; `ensure_data_dirs()` on boot; dead `render_loading` removed; `--help`/`--version` CLI; dropped `crossbeam-channel`, `serde-xml-rs`; `uuid` kept for GATT UUIDs. Ride control: `+/-` ±5 W ERG nudge, `n`/`p` skip/prev step, `e` ERG↔hold, control footer key hints, `paused_seconds` accrual, tests. BLE: Settings `Scan` button, error banner, `ramp_target` 2–3 s linear ramp on target changes. |
| **3 — History & Stats.**                  | `9180f34`    | Sessions drill-down (Braille power(t) vs target(t) replay from `samples`); Stats screen: weekly TSS bars, PR curve `1m/5m/20m`, volume — all from local SQLite.                                                                                                                                                                                                                                                                                                                         |
| **4 — Content & FTP.**                    | `7f71b0b`    | 4 curated workouts (`ftp_test_20min`, `sweet_spot`, `vo2max_30_30`, `recovery`); Workouts lists show `TSS \| duration`; summary prompt `best20×0.95 → Update FTP? [Y/N]`.                                                                                                                                                                                                                                                                                                               |
| **5 — Export (manual).**                  | `67f5165`    | Summary hint `FIT ready at data/.fit/ride_*.fit — drag to Garmin Connect`; manual export docs.                                                                                                                                                                                                                                                                                                                                                                                          |
| **6 — Polish & release.**                 | `d8f76a1`    | `?` keybind help overlay; bump to `1.0.0-rc1` (app + Cargo.toml); tag `v1.0.0-rc1`.                                                                                                                                                                                                                                                                                                                                                                                                     |

Tests: **82 passing**, clippy baseline **18 pre-existing warnings** (dropped 2 with the simulated-data removal). Workouts directory: `data/workouts/*.zwo`.

### What a user can do today

Run `cargo run --release` (optionally `-- path/workout.zwo`). Pair any Bluetooth smart trainer in **Settings → Bluetooth** (a heart-rate strap pairs automatically as a second device — no trainer attached is fine; the Control panel shows a plain `READY — NO RIDE IN PROGRESS` instead of fabricated numbers). Pick one of 5 bundled workouts — including the **Ramp Test**, which a fresh install points new riders straight at, and the 20-min FTP test. Ride ERG with big power/HR text, Braille history, zone gauges, live TSS/IF/NP and step-by-step intervals; pause (`Space`), nudge (`+/-`), hold (`e`). Finish with `Q` → **Save** writes `data/.fit/ride_*.fit` + a `data/olympus.db` history row. Browse rides in **Database → Sessions** with drill-down graphs, and weekly TSS / power records in **Stats**.

---

## 2. Build Plan — Phases 7–14 (the complete training app)

> **Locked slice: Phases 7–12 shipped** (source-of-truth → trust → HR → FTP ramp → Strava PKCE). Phase 12 landed the version gate: **`1.1.0` + tag `v1.1.0`**. Phases 13–14 follow, then `1.2.0`.

### Phase 7 — Docs = source of truth

- [x] Grep-verify every "shipped" claim before writing (the old checkboxes drifted — Phases 0–2 were done but still `[ ]`).
- [x] Compact Phases 0–6 into the table above; reference code **function-first** (`handle_control_key`, `ramp_target`, `version_static`) so line numbers don't rot.
- [x] **Anti-drift rule:** code landings update ROADMAP/README checkboxes in the _same commit_.
- [x] Files: `docs/ROADMAP.md`, `docs/README.md`. Verify: `cargo test`.

### Phase 8 — Trust the numbers

- [x] Pin pause-exclusion end-to-end: `paused_seconds` already freezes clock + accrues (`paused_seconds_excluded_from_ride_time`) — added `tss_frozen_during_pause` asserting TSS's `elapsed_secs` denominator never includes paused time.
- [x] `ELEV/GRAD` are always `0.0` in ERG mode — render `-- (ERG mode)` instead of a confident zero.
- [x] **No made-up data, anywhere:** removed the simulated BLE fallback (`emit_simulated`, `BleState::Simulated`, `rand` dep), the `General`/`Appearance` settings stubs, and the two `(simulated — no trainer)` footers. Control now shows an idle `READY — NO RIDE IN PROGRESS` panel when no ride is running (`render_control_idle`); `c` / Main→Control just navigate, and `Space`/`Enter` on the idle panel starts a ride.
- [x] Files: `src/app.rs`, `src/ble.rs`, `src/math.rs`, `src/render.rs`, `src/main.rs`, `src/nav.rs`, `Cargo.toml`. Verify: new TSS-pause test, idle-render path covered by the existing control smoke tests.

### Phase 9 — HR strap merge

- [x] Second peripheral `0x2A37` Heart Rate Measurement alongside the FTMS trainer; merged into `LiveData.hr` with source priority (strap wins when present); cadence stays `CrankTracker`.
- [x] `ble.rs`: dual GATT subscription + grouped scan (`find_sensors` classifies peripherals by service UID: FMS/CPS → trainer, HRM-only → strap); `Connected { trainer, strap }` reports both names; Settings + System show the strap row.
- [x] Unit tests: strap-over-trainer priority (`parse_notification` suppress path + end-to-end merge), dropped-strap fallback (trainer HR resumes), no-trainer idle state (Phase 8).
- [x] Risk: multi-peripheral flake on BlueZ → reuse Phase 0–2 reconnect/Scan; keep single-trainer ERG until stable.

### Phase 10 — FTP ramp test + first-ride onboarding

- [x] Ship `data/workouts/ramp_test.zwo` (**Warmup 10 m → 25 m Ramp from 100 W at +20 W/min → Cooldown 5 m**) via the existing `Ramp` parser (`src/erg.rs`): a `Ramp` with `PowerLow`+`RampRate` (or `PowerHigh`) expands to a 1-minute ascending staircase and tags the workout `is_ramp_test`.
- [x] Detection formula: **FTP = 0.75 × best 60-s power**, reusing `best_rolling_mean` (`src/math.rs`) inside `ftp_estimate()` (`src/app.rs`); ramp-test rides switch the summary prompt's window while normal rides keep `best20×0.95` — all through the existing `confirm_ftp` Y/N prompt (Phase 4).
- [x] Onboarding: with no session history + no trainer, Main shows a `NEW RIDER? … Ramp Test` hint under the menu (`main_draw`, `has_ride_history` seeded from the DB at startup); it clears after the first saved ride.
- [x] Verify: `ramp_rate_expands_to_ascending_minute_steps`, `ramp_test_suggestion_uses_best60_times_075`, `onboarding_hint_guides_new_rider_until_history_exists`, and `shipped_workouts_parse_and_have_totals` covers `ramp_test`. Version gate: bump to `1.0.0`, tag `v1.0.0`.

### Phase 11 — Distribution & installation

- [x] **Release pipeline (GitHub Actions):** push a `v*` tag → `cargo build --release --locked` on six native runners (linux/macos/windows × x86_64/arm64, so Bluetooth + bundled SQLite compile against the real platform SDK) → `scripts/package-release.sh` lays out each archive and writes the `.sha256` sidecars the wizards download → GitHub Release. Gated on the shared `checks.yml` (fmt/clippy/test), on `Cargo.toml`'s version matching the tag, and on each binary reporting the tag's version from `--version` (which also proves the artifact runs on that platform). `--strict` refuses to publish a partial six-target set. Tags with a semver pre-release suffix publish as a GitHub pre-release, so `src/update.rs` (which polls `/releases/latest`) never offers one to users. `.tar.gz` builds are byte-reproducible via `SOURCE_DATE_EPOCH`. An existing tag can be re-run from the Actions tab (`workflow_dispatch`) — the way to give the already-pushed `v1.0.0` / `v1.0.0-rc1` / `v1.1.0` tags their first release. The same script runs by hand to stage artifacts locally.
- [x] **Native Linux packages**, on top of the wizards' `tar.gz`: the same Linux binaries repackaged by `scripts/package-native.sh` (nfpm) as Debian/Ubuntu `.deb`, Arch `.pkg.tar.zst`, and Fedora/RHEL `.rpm` - two architectures x three formats, each with a `.sha256` sidecar. Payload is `/usr/bin/olympus` (launcher), `/usr/bin/olympus-core` (the binary), `/usr/share/olympus/workouts/*.zwo`, and the `LICENSE`. `packaging/nfpm.yaml` holds the metadata; `packaging/launcher/olympus` is the launcher. Ride data still lands in `~/.local/share/olympus/data`, the same path the wizard uses, so installing both ways cannot split the data. The launcher seeds workouts and a first-run `profile.json` on first run and never clobbers edited data. libdbus is a hard dependency (`libdbus-1-3` / `dbus-libs` / `dbus`); the bluetooth stack is a `Recommends`/`Suggests` rather than a hard dep.
- [ ] Windows `.msi` + macOS `.dmg`, still deferred: both need a code-signing certificate to be installable without warnings, which this project does not have. Not a packaging problem - a credentials problem.
- [x] **Setup wizard / install scripts** for a future Downloads page: `scripts/install.sh` (Linux/macOS) + `scripts/install.ps1` (Windows) that detect the OS/arch, fetch the matching release artifact (`olympus-<tag>-<os>-<arch>.tar.gz|.zip` + `.sha256`), verify the SHA-256 when published (`OLYMPUS_REQUIRE_CHECKSUM=1` / `-RequireChecksum` to enforce), install the binary plus a `data`-home launcher, seed `data/workouts` + a first-run `profile.json`, and print the platform Bluetooth note. **Auto-update = docs only: re-running the wizard always installs the latest release.**
- [x] Per-OS Bluetooth setup notes — Windows/macOS (grant Bluetooth permission; no `bluetoothd -E` tweak) alongside the existing Linux guide; the wizard prints the right one for the detected OS.
- [WIP] Downloads page (once the website is ready) links the platform artifacts + wizard, with a pinned release hash so the scripts are auditable.
- [x] `scripts/package-release.sh` verified locally: all six target shapes packaged, archive layouts + `.sha256` sidecars round-trip through `sha256sum -c`, filenames match what both wizards request, a partial set is reported and `--strict` refuses it, and `.tar.gz` is byte-identical across runs.
- [x] `scripts/package-native.sh` verified locally: all six native packages build for both a final and a prerelease tag; internal versions come out right per format (deb `1.1.0~rc1`, rpm `1.1.0~rc1`, Arch `pkgver 1.1.0rc1-1` - Arch drops a `-` suffix, so the script strips it, otherwise an rc would collide with the final release); dependencies land in each format's metadata; the launcher is tested end-to-end (seeds the data home, chdirs, forwards argv, keeps edited data, survives a missing core or share dir); and every bad-input path gives a clear error. Contents are checked by re-opening each package, and permissions are asserted - the two binaries must be owner-executable, the workouts must not. That last check is what makes the staging `chmod` trustworthy rather than assumed. Verified with the Arch package locally; the deb and rpm readers only exist on the release host, so those two are checked in CI.
- [ ] Verify on a real tag: first end-to-end release, then the setup wizard installs on an untouched machine (VM smoke test) and a `cargo install --path .` smoke test.

### Phase 12 — Auto-upload to Strava

- [x] `reqwest` + `oauth2` (PKCE); token + refresh persisted at `data/user/strava.json`, **gitignored, never committed** (mirrors `profile.json` location) — `src/strava.rs:13,281`.
- [x] On Save (`finish_ride` `src/main.rs:94`) upload the FIT via Strava multipart; offline → queue the file and retry next boot (`strava::try_upload_or_queue`, `retry_queued_uploads`, `src/bin/strava-auth.rs` helper).
- [x] Strava-first: Garmin Connect has no public upload API, so Garmin→Strava fan-out stays manual; a Zwift bridge is out of scope here.
- [x] Verify: token-refresh unit tests (`strava::tests` 10 passing); one manual upload e2e against a real account (run `STRAVA_CLIENT_ID`/`STRAVA_CLIENT_SECRET` `cargo run --bin strava-auth`, then Save a ride).

## Phaseless - After MVP is met

### Training depth

- [ ] In-app workout creator (TUI editor → writes `data/workouts/name.zwo`).
- [ ] Plans / weekly calendar reusing `samples` + TSS; `load`/`fatigue` schema columns → fitness/freshness chart.
- [ ] Interval-adherence score (Rouvy-execution style); power-curve history + season compare.
- [ ] Virtual shifting / second FTMS field — staged _after_ Garmin accepts a shifting-flagged FIT.
- [ ] Each sub-item ships with tests + doc checkbox (Phase 7 rule).

### Phase 14 — In-app update check

- [x] On startup, `reqwest`-poll the GitHub latest release (silent, non-blocking, 2 s timeout, `data/user/update_cache.json` cached); if a newer tag exists, show a banner in the UI ("Update available: vX.Y.Z — re-run scripts/install.sh to update") rather than self-updating — `src/update.rs:13`, `src/app.rs:477`, `src/main.rs:206`, `src/render.rs:1982`.
- [x] Optional: wizard's pinned release hash stays docs-only; never auto-install over a user's data home.
- [x] Verify: offline boot stays instant (timeout + cached result); notice appears once per boot, dismissible (`Esc`/`u`, `App::handle_key_press:1368`).

### Phase 15 - Full Triathlon Suite

- [x] Parsers/Writers for DSML/DRML (Draconis Swimming/Running Markup Languages, XML-based)
- [ ] Week/Month/Block/Year-plan structs, hierarchical structure
- [ ] Automatic generation of plans from raw data
- [ ] Focus-based terminal navigation w/ highlighting (current arrow-based navigation is inconsistent and confusing, especially in settings.)
- [ ] Refresh the stats page. Things like volume measured in km/h make no sense.

### Phase 16 - Final Polishing

- [ ] Color palettes and universal 24-bit RGB regardless of platform (Ratatui handles most of this)
- [ ] Customizable Control Panel Screens

---

## 3. Tracked, Not Built

- **GPX / SIM gradient mode** — needs GPX parsing, gradient→watts physics, Braille elevation profile. ERG stays default; `ELEV/GRAD` show `--` (Phase 8) until then.
- **Adaptive AI / Plan Builder full moat** — the deterministic `best20×0.95` FTP heuristic is the shipped 80 %; ML/plan-generation needs weeks of history and stays beyond.
- **Mobile / companion app** — terminal-only product; a companion is a different product.
- **Multi-user / profiles** — single `profile.json` is fine for 1.0.
- **Garmin Connect direct upload** — no public API; Strava path in Phase 12.

## 4. Dropped Entirely — Do Not Build

- **3D / video / AR worlds** (Zwift 12 worlds, Rouvy 1 300 videos) — terminal Braille cannot compete.
- **MMO racing / live opponents / drafting** — needs server, physics, anti-cheat; Olympus integrates _out_ via FIT.
- **Social feed / kudos / clubs / segments hosting** — Strava's network effect; Olympus uploads _to_ Strava, never hosts.
- **Subscription / marketplace** — contradicts the local SQLite + git-tracked `profile.json` + RPi-garage promise.

## 5. Risks & Mitigations

- **BT flake on Linux BlueZ** (single peripheral) → `Scan` button + heartbeat (live) + honest idle panel when nothing to read. Phase 9 adds a second peripheral — grow cautiously, keep single-trainer ERG until stable.
- **FIT rejected by Garmin** → `fitparser` round-trip tests (extend to assert `total_calories` + `start`); Phase 12 asserts on the upload API response.
- **TSS inflation when paused** → Phase 8 pins the exclusion as a test.
- **Stats perf on thousands of samples** → `LIMIT` + indexed `samples.session_id` (live); Phase 13 reuses pre-aggregated `fit_sessions`.
- **Strava OAuth token exposure** → token file gitignored, least-privilege scopes, refresh-token rotation, never in logs.
- **Roadmap drift** → Phase 7 rule: same-commit doc updates + grep-verify shipped claims before writing.

## 6. How to Use This Roadmap

- Issues/PRs reference a Phase (e.g. `Phase 9: HR strap merge`).
- 1.0 is shipped; the **locked slice is Phases 7–10**. Anything else targets `1.1` or the backlog beyond.
- When a Phase lands, update `docs/README.md` Feature Status **in the same commit** and bump the version string at `App::version_static()`.

_Last updated: 2026-09-30 · Owner: @amundgaard · Status: 1.1 shipped · Phases 7–12 done · Phase 11 install scripts + release pipeline + native Linux packages done_
