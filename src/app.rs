/*
* Core App Runtime for the Olympus TUI
* Copyright (C) 2026 Simon Stordal Amundgård
*
* This program is free software: you can redistribute it and/or modify
* it under the terms of the GNU General Public License as published by
* the Free Software Foundation, either version 3 of the License, or
* any later version.
*
* This program is distributed in the hope that it will be useful,
* but WITHOUT ANY WARRANTY; without even the implied warranty of
* MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
* GNU General Public License for more details.
*
* You should have received a copy of the GNU General Public License
* along with this program.  If not, see http://www.gnu.org/licenses.
*/

use super::data::UserProfile;
use super::erg::{Workout, WorkoutStep};
use super::math;
use super::nav::{MainSelection, Selections};

use crossterm::event::KeyCode;

// Live data from device
#[allow(dead_code)]
pub struct LiveData {
    // Power
    pub crnt_pwr: u16,
    pub avg_20min_pwr: u16,
    pub avg_10min_pwr: u16,
    pub avg_5min_pwr: u16,
    pub avg_3min_pwr: u16,
    pub avg_1min_pwr: u16,
    pub avg_30sec_pwr: u16,
    pub avg_10sec_pwr: u16,
    pub avg_3sec_pwr: u16,
    pub avg_pwr: u16,
    pub max_pwr: u16,
    pub target_pwr: u16,
    pub normalized_pwr: f32,
    // Cadence
    pub crnt_rpm: u16,
    pub avg_rpm: u16,
    pub max_rpm: u16,
    pub target_rpm: u16,
    // Heart rate
    pub crnt_hr: u16,
    pub avg_hr: u16,
    pub max_hr: u16,
    pub target_hrz: u16,
    // Velocity
    pub crnt_vel: f32,
    pub max_vel: f32,
    pub avg_vel: f32,
    // Gradient/Elevation
    pub grad: f32,
    pub alti: f32,
    pub egain: f32,
    pub eloss: f32,
    // Energy
    pub calories: f32,
    pub kj: f32,
    // TSS / IF
    pub tss: f32,
    pub ifac: f32,
    // Time (seconds) spent in each of the 7 Coggan power zones.
    pub zone_seconds: [u64; 7],
    // Elapsed
    pub elapsed_secs: u32,
    pub elapsed_distance: f32,
}
impl LiveData {
    pub fn new() -> Self {
        Self {
            // Power
            crnt_pwr: 0,
            avg_20min_pwr: 0,
            avg_10min_pwr: 0,
            avg_5min_pwr: 0,
            avg_3min_pwr: 0,
            avg_1min_pwr: 0,
            avg_30sec_pwr: 0,
            avg_10sec_pwr: 0,
            avg_3sec_pwr: 0,
            avg_pwr: 0,
            max_pwr: 0,
            target_pwr: 0,
            normalized_pwr: 0.0,
            // Cadence
            crnt_rpm: 0,
            avg_rpm: 0,
            max_rpm: 0,
            target_rpm: 0,
            // Heart rate
            crnt_hr: 0,
            avg_hr: 0,
            max_hr: 0,
            target_hrz: 0,
            // Velocity
            crnt_vel: 0.0,
            avg_vel: 0.0,
            max_vel: 0.0,
            // Gradient/Elevation
            grad: 0.0,
            alti: 0.0,
            egain: 0.0,
            eloss: 0.0,
            // Calories
            kj: 0.0,
            calories: 0.0,
            // TSS / IF
            tss: 0.0,
            ifac: 0.0,
            // Zone time
            zone_seconds: [0; 7],
            // Elapsed
            elapsed_secs: 0,
            elapsed_distance: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        pwr: u16,
        rpm: u16,
        hr: u16,
        vel: f32,
        grad: f32,
        alti: f32,
        egain: f32,
        eloss: f32,
    ) {
        self.crnt_pwr = pwr;
        self.crnt_rpm = rpm;
        self.crnt_hr = hr;
        self.crnt_vel = vel;
        self.grad = grad;
        self.alti = alti;
        self.egain = egain;
        self.eloss = eloss;

        if pwr > self.max_pwr {
            self.max_pwr = pwr;
        }
        if hr > self.max_hr {
            self.max_hr = hr;
        }
        if vel > self.max_vel {
            self.max_vel = vel;
        }
    }
}

pub struct UserData {
    pub profile: UserProfile,
}
impl UserData {
    pub fn new(profile: UserProfile) -> Self {
        Self { profile }
    }
    pub fn ftp(&self) -> u16 {
        self.profile.ftp
    }
}

#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Screen {
    #[default]
    Main,
    Control,
    Database,
    Settings,
    Devices,
    Stats,
    /// Drill-down view of a single stored session (Phase 3).
    SessionDetail,
    /// Table-based workout builder (Phase 17).
    MakeWorkout,
}

#[derive(PartialEq, Debug)]
pub enum Action {
    Continue,
    Quit,
    /// Ask the BLE driver to disconnect and re-scan for a trainer.
    Scan,
}

/// Lifecycle state of the current ride session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RideState {
    /// No ride in progress (Main / Database screens).
    #[default]
    Idle,
    /// Ride is live on the Control panel.
    Running,
    /// Ride is live but the clock / recording are frozen.
    Paused,
    /// The end-of-ride summary dialog is open.
    Summary,
}

/// Connection status of the BLE trainer, surfaced to the System panel and the
/// workout loading overlay.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum BleUiState {
    /// Driver hasn't reported yet.
    #[default]
    Idle,
    Scanning,
    Connecting,
    Connected,
    Error(String),
}

impl BleUiState {
    /// A short screen-readable label for the state.
    pub fn label(&self) -> &str {
        match self {
            BleUiState::Idle => "IDLE",
            BleUiState::Scanning => "SCANNING",
            BleUiState::Connecting => "CONNECTING",
            BleUiState::Connected => "CONNECTED",
            BleUiState::Error(_) => "ERROR",
        }
    }
}

/// Capacity (in samples) of the rolling power, heart rate, and cadence history buffers.
/// The power buffer must hold a full 20-min FTP test (1200 samples at 1 Hz) so the
/// post-ride FTP suggestion can read a `best20`.
pub const POWER_HISTORY_CAPACITY: usize = 1200;
pub const HR_HISTORY_CAPACITY: usize = 300;
pub const RPM_HISTORY_CAPACITY: usize = 300;
pub const VEL_HISTORY_CAPACITY: usize = 300;

/// Number of rows shown in the Settings → Preferences panel.
pub const PREFERENCES_COUNT: usize = 4;

/// Which list is active in the Database screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseTab {
    Workouts,
    Sessions,
}

/// Cursor state for the Database (workout / session) screen.
pub struct DatabaseState {
    pub tab: DatabaseTab,
    /// Index of the highlighted row within the active list.
    pub selected: usize,
    /// Loaded workout files, in display order.
    pub workouts: Vec<crate::data::WorkoutEntry>,
    /// Stored session history, newest first.
    pub sessions: Vec<crate::data::StoredSession>,
    /// Set once the data has been loaded, so we don't rescan every frame.
    pub loaded: bool,
}
impl Default for DatabaseState {
    fn default() -> Self {
        Self {
            tab: DatabaseTab::Workouts,
            selected: 0,
            workouts: Vec::new(),
            sessions: Vec::new(),
            loaded: false,
        }
    }
}
impl DatabaseState {
    fn len(&self) -> usize {
        match self.tab {
            DatabaseTab::Workouts => self.workouts.len(),
            DatabaseTab::Sessions => self.sessions.len(),
        }
    }
    /// Move the cursor by `delta` (-1 / +1), clamped to the list bounds. Safe
    /// even when a list is empty.
    pub fn move_cursor(&mut self, delta: isize) {
        let len = self.len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        let next = self.selected as isize + delta;
        self.selected = next.clamp(0, len as isize - 1) as usize;
    }
    pub fn selected_workout(&self) -> Option<&crate::data::WorkoutEntry> {
        self.workouts.get(self.selected)
    }
    pub fn _selected_session(&self) -> Option<&crate::data::StoredSession> {
        self.sessions.get(self.selected)
    }
    fn ensure_selected_in_range(&mut self) {
        let len = self.len();
        if len > 0 && self.selected >= len {
            self.selected = len - 1;
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SessionDetail {
    pub session: crate::data::StoredSession,
    pub samples: Vec<crate::data::Sample>,
}

/// Aggregated stats (weekly TSS + power curve + volume) for the Stats screen,
/// computed once when the screen is first opened.
#[derive(Default)]
pub struct StatsState {
    pub summary: crate::data::StatsSummary,
    pub loaded: bool,
}

/// One editable row in the Make Workout builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuilderStep {
    pub duration_secs: u32,
    pub target_power: u16,
}

/// In-memory workout builder. Nothing is written to disk yet; `Enter` turns
/// the rows into a [`Workout`] and starts a ride with it.
pub struct WorkoutBuilder {
    pub name: String,
    pub steps: Vec<BuilderStep>,
    /// Highlighted row in the step table.
    pub selected: usize,
    /// When true, printable keys edit `name_draft` instead of the table.
    pub editing_name: bool,
    pub name_draft: String,
}

impl Default for WorkoutBuilder {
    fn default() -> Self {
        Self::for_ftp(0)
    }
}

impl WorkoutBuilder {
    /// Seed a sensible warmup / effort / cooldown ramp at the rider's FTP.
    pub fn for_ftp(ftp: u16) -> Self {
        let base = if ftp == 0 { 150 } else { ftp };
        let pct = |p: u32| ((base as u32 * p / 100).clamp(40, 1200)) as u16;
        Self {
            name: "New Workout".to_string(),
            steps: vec![
                BuilderStep {
                    duration_secs: 300,
                    target_power: pct(50),
                },
                BuilderStep {
                    duration_secs: 300,
                    target_power: pct(80),
                },
                BuilderStep {
                    duration_secs: 300,
                    target_power: pct(50),
                },
            ],
            selected: 0,
            editing_name: false,
            name_draft: String::new(),
        }
    }

    pub fn total_seconds(&self) -> u32 {
        self.steps.iter().map(|s| s.duration_secs).sum()
    }

    /// Convert the table into the schedule the ride engine consumes.
    pub fn to_workout(&self) -> Workout {
        let mut steps = Vec::new();
        let mut t = 0u32;
        for step in &self.steps {
            if step.duration_secs == 0 {
                continue;
            }
            let end = t + step.duration_secs;
            steps.push(WorkoutStep {
                start_secs: t,
                end_secs: end,
                target_power: step.target_power,
            });
            t = end;
        }
        Workout {
            name: Some(self.name.clone()),
            total_seconds: t,
            steps,
            is_ramp_test: false,
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        if self.steps.is_empty() {
            self.selected = 0;
            return;
        }
        let next = self.selected as isize + delta;
        self.selected = next.clamp(0, self.steps.len() as isize - 1) as usize;
    }

    pub fn adjust_power(&mut self, delta: i16) {
        if let Some(step) = self.steps.get_mut(self.selected) {
            let next = i32::from(step.target_power) + i32::from(delta);
            step.target_power = next.clamp(0, 1500) as u16;
        }
    }

    pub fn adjust_duration(&mut self, delta_secs: i32) {
        if let Some(step) = self.steps.get_mut(self.selected) {
            let next = step.duration_secs as i64 + delta_secs as i64;
            step.duration_secs = next.clamp(30, 7200) as u32;
        }
    }

    /// Insert a copy of the selected row after it.
    pub fn add_step(&mut self) {
        let step = self
            .steps
            .get(self.selected)
            .copied()
            .unwrap_or(BuilderStep {
                duration_secs: 300,
                target_power: 100,
            });
        let at = (self.selected + 1).min(self.steps.len());
        self.steps.insert(at, step);
        self.selected = at;
    }

    /// Remove the selected row, always keeping at least one step.
    pub fn remove_step(&mut self) {
        if self.steps.len() <= 1 {
            return;
        }
        let at = self.selected.min(self.steps.len() - 1);
        self.steps.remove(at);
        self.selected = at.min(self.steps.len() - 1);
    }

    pub fn begin_name_edit(&mut self) {
        self.name_draft = self.name.clone();
        self.editing_name = true;
    }

    pub fn commit_name_edit(&mut self) {
        let trimmed = self.name_draft.trim();
        self.name = if trimmed.is_empty() {
            "New Workout".to_string()
        } else {
            trimmed.to_string()
        };
        self.editing_name = false;
    }
}

/// Which rider profile field is being edited in the Settings screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    Name,
    Weight,
    Height,
    Ftp,
    MaxHr,
}
impl SettingsField {
    const ALL: [SettingsField; 5] = [
        SettingsField::Name,
        SettingsField::Weight,
        SettingsField::Height,
        SettingsField::Ftp,
        SettingsField::MaxHr,
    ];
    pub fn next(self) -> Self {
        let cur = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(cur + 1) % Self::ALL.len()]
    }
    pub fn prev(self) -> Self {
        let cur = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(cur + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

/// Cursor/editor state for the Settings screen.
pub struct SettingsState {
    pub field: SettingsField,
    /// Whether the editor for the active field is open.
    pub editing: bool,
    /// Text buffer while editing.
    pub draft: String,
    /// Whether the profile has unsaved changes to persist.
    pub dirty: bool,
    /// Which pane has keyboard focus (Sidebar = panel list, Content = detail).
    /// `Tab` toggles focus so arrow keys always act on the focused pane.
    pub focus: crate::nav::Focus,
    /// Selected color theme, persisted to `data/user/settings.json`.
    pub palette_name: crate::color::PaletteName,
    /// Wheel circumference in metres for speed/distance calc from wheel revs.
    pub wheel_circumference_m: f32,
    /// Watts added / removed by the Control panel's ERG nudge keys.
    pub erg_step_w: u16,
    /// Live Control dashboard layout preset.
    pub control_layout: crate::data::ControlLayout,
    /// Upload saved rides to Strava automatically while connected.
    pub auto_upload_strava: bool,
    /// Ask for confirmation before quitting.
    pub confirm_quit: bool,
    /// Highlighted row in the Preferences panel.
    pub pref_cursor: usize,
}
impl Default for SettingsState {
    fn default() -> Self {
        Self {
            field: SettingsField::Name,
            editing: false,
            draft: String::new(),
            dirty: false,
            focus: crate::nav::Focus::default(),
            palette_name: crate::color::PaletteName::default(),
            wheel_circumference_m: 2.096,
            erg_step_w: 5,
            control_layout: crate::data::ControlLayout::default(),
            auto_upload_strava: true,
            confirm_quit: true,
            pref_cursor: 0,
        }
    }
}
impl SettingsState {
    /// Return the currently selected color theme as a resolved `Palette`.
    pub fn palette(&self) -> crate::color::Palette {
        self.palette_name.to_palette()
    }
    /// Snapshot the editable settings into the persisted struct.
    pub fn to_settings(&self) -> crate::data::Settings {
        crate::data::Settings {
            palette: self.palette_name,
            wheel_circumference_m: self.wheel_circumference_m,
            erg_step_w: self.erg_step_w,
            control_layout: self.control_layout,
            auto_upload_strava: self.auto_upload_strava,
            confirm_quit: self.confirm_quit,
        }
    }
    /// Draw the current value of a profile field into the editor buffer when
    /// editing starts.
    pub fn begin_edit(&mut self, profile: &UserProfile) {
        self.draft = match self.field {
            SettingsField::Name => profile.username.clone(),
            SettingsField::Weight => format!("{:.1}", profile.weight),
            SettingsField::Height => format!("{:.1}", profile.height),
            SettingsField::Ftp => format!("{}", profile.ftp),
            SettingsField::MaxHr => format!("{}", profile.max_hr),
        };
        self.editing = true;
    }
    /// Parse the buffer back into the profile, clamping to sane ranges.
    pub fn commit_edit(&mut self, profile: &mut UserProfile) {
        match self.field {
            SettingsField::Name => {
                if !self.draft.trim().is_empty() {
                    profile.username = self.draft.trim().to_string();
                }
            }
            SettingsField::Weight => {
                if let Ok(v) = self.draft.trim().parse::<f32>() {
                    profile.weight = v.clamp(30.0, 300.0);
                }
            }
            SettingsField::Height => {
                if let Ok(v) = self.draft.trim().parse::<f32>() {
                    profile.height = v.clamp(120.0, 230.0);
                }
            }
            SettingsField::Ftp => {
                if let Ok(v) = self.draft.trim().parse::<u16>() {
                    profile.ftp = v.clamp(40, 600);
                }
            }
            SettingsField::MaxHr => {
                if let Ok(v) = self.draft.trim().parse::<u16>() {
                    profile.max_hr = v.clamp(80, 250);
                }
            }
        }
        self.editing = false;
        self.draft.clear();
    }
    pub fn cancel_edit(&mut self) {
        self.editing = false;
        self.draft.clear();
    }
}

pub struct App {
    screen: Screen,
    selections: Selections,

    pub livedata: LiveData,
    pub userdata: UserData,

    // Rolling histories used to render the live graphs in the
    // control panel. Capacity is fixed so the buffer never grows unbounded.
    pub power_history: Vec<u64>,
    pub hr_history: Vec<u16>,
    pub rpm_history: Vec<u16>,
    pub vel_history: Vec<f32>,

    /// The currently loaded workout schedule (ERG/ZWO), if any.
    pub workout: Option<Workout>,

    /// Database screen state.
    pub database: DatabaseState,
    /// Settings screen state.
    pub settings: SettingsState,
    /// Whether a quit confirmation dialog is currently visible.
    pub confirm_quit: bool,
    /// Lifecycle state of the current ride session.
    pub ride: RideState,
    /// Latest BLE trainer connection status (updated from the driver each frame).
    pub ble: BleUiState,
    /// Display name of the connected trainer (empty when none).
    pub trainer_name: String,
    /// Display name of the connected HR strap (empty when none).
    pub strap_name: String,
    /// Peripherals seen during the most recent BLE scan (trainers + straps).
    pub discovered_devices: Vec<crate::ble::DiscoveredDevice>,
    /// A few most recent saved rides, for the main-menu overview.
    pub recent_sessions: Vec<crate::data::StoredSession>,
    /// Set by the end-of-ride dialog so the main loop knows to persist or
    /// discard the recording. `Some(true)` = save, `Some(false)` = discard.
    pub pending_save: Option<bool>,
    /// Number of seconds the ride spent paused (excluded from ride time).
    pub paused_seconds: u32,
    /// Name of the workout that produced the just-finished ride (for the
    /// saved-file banner).
    pub last_workout_name: Option<String>,
    /// Manual ERG override: `None` = follow the loaded workout's ERG
    /// schedule; `Some(w)` = hold the trainer at a fixed `w` watts
    /// (the "hold" mode, toggled with `e` on the Control panel).
    pub erg_override: Option<u16>,
    /// Session detail drill-down state (loaded when a session is opened).
    pub session_detail: Option<SessionDetail>,
    /// Stats screen aggregates.
    pub stats: StatsState,
    /// FTP update prompt from the ride summary: `Some(suggested_ftp)` when the
    /// ride's estimate (best 60-s × 0.75 on a ramp test, best 20-min × 0.95
    /// otherwise) clears the current FTP by a margin.
    pub confirm_ftp: Option<u16>,
    /// Whether the `?` keybind reference overlay is showing.
    pub help_open: bool,
    /// Whether the rider has saved at least one ride (or arrived with an
    /// existing session history). Gates the new-rider onboarding hint on Main.
    pub has_ride_history: bool,
    /// Strava upload status banner (shown briefly after Save).
    pub strava_status: Option<String>,
    /// Cached Strava connection state for the Settings panel.
    pub strava_connected: bool,
    /// Update-check banner (Phase 14): "new release available — re-run installer".
    pub update_notice: Option<String>,
    /// Table-based workout builder state (Make Workout screen).
    pub make_workout: WorkoutBuilder,
    /// Deterministic "suggested for today" workout for the Main screen card.
    pub suggested_workout: Option<crate::data::WorkoutEntry>,
}

/// Deterministic FTP estimate for the end-of-ride summary prompt. The window
/// depends on the workout: a ramp test uses the best 60-s power × 0.75, every
/// other ride the best 20-min power × 0.95.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FTPEstimate {
    /// Width of the rolling mean window in seconds (60 for ramp tests,
    /// 1200 otherwise).
    pub window_seconds: u32,
    /// Best mean power inside that window over the ride.
    pub best_power: u16,
    /// Multiplier applied to `best_power` to arrive at `suggested`.
    pub multiplier: f64,
}

impl FTPEstimate {
    /// The rounded, un-gated FTP suggestion.
    pub fn suggested(&self) -> u16 {
        (f64::from(self.best_power) * self.multiplier).round() as u16
    }
}

impl App {
    pub fn new(livedata: LiveData, userdata: UserData) -> Self {
        let settings_data = crate::data::load_settings();
        let ftp = userdata.ftp();
        let suggested_workout = crate::data::suggested_workout(ftp);
        Self {
            livedata,
            userdata,
            screen: Screen::default(),
            selections: Selections::new(),
            power_history: Vec::with_capacity(POWER_HISTORY_CAPACITY),
            hr_history: Vec::with_capacity(HR_HISTORY_CAPACITY),
            rpm_history: Vec::with_capacity(RPM_HISTORY_CAPACITY),
            vel_history: Vec::with_capacity(VEL_HISTORY_CAPACITY),
            workout: None,
            database: DatabaseState::default(),
            settings: SettingsState {
                palette_name: settings_data.palette,
                wheel_circumference_m: settings_data.wheel_circumference_m,
                erg_step_w: settings_data.erg_step_w,
                control_layout: settings_data.control_layout,
                auto_upload_strava: settings_data.auto_upload_strava,
                confirm_quit: settings_data.confirm_quit,
                ..SettingsState::default()
            },
            confirm_quit: false,
            ride: RideState::Idle,
            ble: BleUiState::Idle,
            trainer_name: String::new(),
            strap_name: String::new(),
            discovered_devices: Vec::new(),
            recent_sessions: Vec::new(),
            pending_save: None,
            paused_seconds: 0,
            last_workout_name: None,
            erg_override: None,
            session_detail: None,
            stats: StatsState::default(),
            confirm_ftp: None,
            help_open: false,
            has_ride_history: false,
            strava_status: None,
            strava_connected: false,
            update_notice: None,
            make_workout: WorkoutBuilder::for_ftp(ftp),
            suggested_workout,
        }
    }
    pub fn screen(&self) -> Screen {
        self.screen
    }
    pub fn userdata(&self) -> &UserData {
        &self.userdata
    }
    pub fn make_workout(&self) -> &WorkoutBuilder {
        &self.make_workout
    }
    pub fn suggested_workout(&self) -> Option<&crate::data::WorkoutEntry> {
        self.suggested_workout.as_ref()
    }

    /// Loads a workout schedule into the app. `None` clears it (free ride).
    pub fn set_workout(&mut self, workout: Option<Workout>) {
        self.workout = workout;
    }

    pub fn workout(&self) -> Option<&Workout> {
        self.workout.as_ref()
    }
    pub fn selections(&self) -> &Selections {
        &self.selections
    }

    pub fn version(&self) -> &str {
        Self::version_static()
    }

    /// The Olympus release version string.
    pub fn version_static() -> &'static str {
        "1.1.0"
    }
    pub fn user(&self) -> &str {
        &self.userdata.profile.username
    }

    /// Mutable access to the rider profile (used by the Settings editor).
    pub fn _profile_mut(&mut self) -> &mut UserProfile {
        &mut self.userdata.profile
    }

    /// Persist the current rider profile back to JSON.
    pub fn save_profile(&self) -> Result<(), String> {
        crate::data::save_profile(&self.userdata.profile)
    }

    /// Persist every rider-facing setting (theme, wheel size, preferences) to
    /// `data/user/settings.json` in one shot.
    pub fn persist_settings(&self) -> Result<(), String> {
        crate::data::save_settings(&self.settings.to_settings())
    }
    /// A short, style-appropriate Bluetooth status line: trainer name (or a
    /// placeholder) plus the current connection-state label.
    pub fn connection(&self) -> (String, BleUiState) {
        let name = if self.trainer_name.is_empty() {
            "No trainer".to_string()
        } else {
            self.trainer_name.clone()
        };
        (name, self.ble.clone())
    }

    /// Whether an HR strap is currently paired. While it is, the strap is the
    /// authoritative HR source (trainer-side HR is suppressed in the driver).
    pub fn strap_connected(&self) -> bool {
        self.ble == BleUiState::Connected && !self.strap_name.is_empty()
    }

    /// Refresh the cached Strava connection flag from disk.
    pub fn refresh_strava(&mut self) {
        self.strava_connected = crate::strava::is_connected();
    }

    // ---------------------------------------------------------------------
    // Ride session engine
    // ---------------------------------------------------------------------

    /// True when the ride clock and recording should advance (i.e. a ride is
    /// loaded and it isn't paused or showing the summary dialog).
    pub fn is_recording(&self) -> bool {
        self.screen == Screen::Control && self.ride == RideState::Running
    }

    /// Whether the ride has begun at all (running or paused).
    pub fn in_ride(&self) -> bool {
        matches!(
            self.ride,
            RideState::Running | RideState::Paused | RideState::Summary
        )
    }

    /// Reset all ride metrics and histories for a brand-new session.
    pub fn reset_ride(&mut self) {
        self.livedata = LiveData::new();
        self.power_history.clear();
        self.hr_history.clear();
        self.rpm_history.clear();
        self.vel_history.clear();
        self.paused_seconds = 0;
        self.pending_save = None;
        self.erg_override = None;
        self.confirm_ftp = None;
    }

    /// Move to the Control panel, starting a fresh ride if none is active.
    pub fn start_ride(&mut self, fresh: bool) {
        if fresh {
            self.reset_ride();
        }
        self.ride = RideState::Running;
        self.screen = Screen::Control;
    }

    /// Toggle pause / resume on the Control panel.
    pub fn toggle_pause(&mut self) {
        match self.ride {
            RideState::Running => self.ride = RideState::Paused,
            RideState::Paused => self.ride = RideState::Running,
            _ => {}
        }
    }

    /// Open the end-of-ride summary dialog.
    pub fn open_summary(&mut self) {
        if matches!(self.ride, RideState::Running | RideState::Paused) {
            self.ride = RideState::Summary;
        }
        self.confirm_ftp = self.ftp_suggestion();
    }

    /// Deterministic FTP estimate: picks the best window and multiplier based on
    /// the loaded workout (ramp test vs. normal).
    pub fn ftp_estimate(&self) -> Option<FTPEstimate> {
        let powers: Vec<u16> = self
            .power_history
            .iter()
            .map(|&p| p.min(u16::MAX as u64) as u16)
            .collect();
        let is_ramp = self.workout.as_ref().is_some_and(|w| w.is_ramp_test);
        if is_ramp {
            let best = crate::math::best_rolling_mean(&powers, 60);
            if best == 0 {
                return None;
            }
            Some(FTPEstimate {
                window_seconds: 60,
                best_power: best,
                multiplier: 0.75,
            })
        } else {
            let best = crate::math::best_rolling_mean(&powers, 1200);
            if best == 0 {
                return None;
            }
            Some(FTPEstimate {
                window_seconds: 1200,
                best_power: best,
                multiplier: 0.95,
            })
        }
    }

    /// Deterministic "AI FTP detection": calls `ftp_estimate()` and gates the
    /// suggestion so the prompt only fires when it meaningfully beats the
    /// rider's current FTP by 5 W.
    pub fn ftp_suggestion(&self) -> Option<u16> {
        self.ftp_estimate().and_then(|e| {
            let suggested = e.suggested();
            (suggested > self.userdata.ftp() + 5).then_some(suggested)
        })
    }

    /// Adopt the FTP the summary dialog suggested, persisting to the profile.
    pub fn apply_ftp_suggestion(&mut self, ftp: u16) {
        self.userdata.profile.ftp = ftp;
        let _ = self.save_profile();
        self.confirm_ftp = None;
    }

    /// Close the summary dialog and return to the ride (resume).
    pub fn resume_from_summary(&mut self) {
        if self.ride == RideState::Summary {
            self.ride = RideState::Running;
        }
        self.confirm_ftp = None;
    }

    /// Save or discard the ride, returning to the Main menu. The main loop
    /// drains `pending_save` to persist the FIT file + samples.
    pub fn finish_ride(&mut self, save: bool, workout_name: Option<String>) {
        self.pending_save = Some(save);
        self.ride = RideState::Idle;
        self.screen = Screen::Main;
        self.confirm_ftp = None;
        if save {
            self.last_workout_name = workout_name;
        }
    }

    /// Pushes the current power reading onto the rolling history buffer.
    pub fn push_power_history(&mut self) {
        if self.power_history.len() >= POWER_HISTORY_CAPACITY {
            self.power_history.remove(0);
        }
        self.power_history.push(self.livedata.crnt_pwr as u64);
    }

    pub fn power_history(&self) -> &[u64] {
        &self.power_history
    }

    /// Pushes the current heart rate onto the rolling history buffer.
    pub fn push_hr_history(&mut self) {
        if self.hr_history.len() >= HR_HISTORY_CAPACITY {
            self.hr_history.remove(0);
        }
        self.hr_history.push(self.livedata.crnt_hr);
    }

    pub fn hr_history(&self) -> impl Iterator<Item = u64> + '_ {
        self.hr_history.iter().map(|&x| u64::from(x))
    }

    /// Pushes the current cadence onto the rolling history buffer.
    pub fn push_rpm_history(&mut self) {
        if self.rpm_history.len() >= RPM_HISTORY_CAPACITY {
            self.rpm_history.remove(0);
        }
        self.rpm_history.push(self.livedata.crnt_rpm);
    }

    pub fn rpm_history(&self) -> impl Iterator<Item = u64> + '_ {
        self.rpm_history.iter().map(|&x| u64::from(x))
    }

    /// Pushes the current road speed onto the rolling history buffer.
    pub fn push_velocity_history(&mut self) {
        if self.vel_history.len() >= VEL_HISTORY_CAPACITY {
            self.vel_history.remove(0);
        }
        self.vel_history.push(self.livedata.crnt_vel);
    }

    pub fn vel_history(&self) -> &[f32] {
        &self.vel_history
    }

    // Rolling window sizes (seconds) for the power averages shown on screen.
    const PWR_20MIN_S: usize = 1200;
    const PWR_10MIN_S: usize = 600;
    const PWR_5MIN_S: usize = 300;

    /// Recomputes the derived ride metrics (power/cadence/HR averages, rolling
    /// windows, NP, IF, TSS, kJ, calories) from the recorded history buffers.
    /// `sample_rate_hz` is how often history is pushed (usually ~1/s).
    pub fn recompute_metrics(&mut self, ftp: u16, sample_rate_hz: f64) {
        let sample_len = std::cmp::max(1, sample_rate_hz.round() as usize);

        let pwr_20_bins = Self::PWR_20MIN_S / sample_len;
        let pwr_10_bins = Self::PWR_10MIN_S / sample_len;
        let pwr_5_bins = Self::PWR_5MIN_S / sample_len;

        // Whole-ride averages.
        self.livedata.avg_pwr =
            math::rolling_mean(&self.power_history, self.power_history.len()).round() as u16;
        self.livedata.avg_rpm = math::rolling_mean(
            &self
                .rpm_history
                .iter()
                .map(|&x| u64::from(x))
                .collect::<Vec<_>>(),
            usize::MAX,
        )
        .round() as u16;
        self.livedata.avg_hr = math::rolling_mean(
            &self
                .hr_history
                .iter()
                .map(|&x| u64::from(x))
                .collect::<Vec<_>>(),
            usize::MAX,
        )
        .round() as u16;

        // Rolling power windows (best effort — uses whatever has accumulated).
        self.livedata.avg_20min_pwr =
            math::rolling_mean(&self.power_history, pwr_20_bins).round() as u16;
        self.livedata.avg_10min_pwr =
            math::rolling_mean(&self.power_history, pwr_10_bins).round() as u16;
        self.livedata.avg_5min_pwr =
            math::rolling_mean(&self.power_history, pwr_5_bins).round() as u16;

        // Maxes from history.
        self.livedata.max_pwr = self
            .power_history
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .min(u16::MAX as u64) as u16;
        self.livedata.max_rpm = self.rpm_history.iter().copied().max().unwrap_or(0);
        self.livedata.max_hr = self.hr_history.iter().copied().max().unwrap_or(0);

        // Performance metrics.
        let np = math::normalized_power(&self.power_history, sample_rate_hz);
        self.livedata.normalized_pwr = np as f32;
        let ifac = math::intensity_factor(np, ftp as f64);
        self.livedata.ifac = ifac as f32;
        self.livedata.tss =
            math::tss(np, ifac, ftp as f64, self.livedata.elapsed_secs as f64) as f32;

        let kj = math::energy_kj(
            self.livedata.avg_pwr as f64,
            self.livedata.elapsed_secs as f64,
        );
        self.livedata.kj = kj as f32;
        self.livedata.calories = math::calories_kcal(kj) as f32;

        // Average velocity from accumulated distance and time.
        if self.livedata.elapsed_secs > 0 {
            let hours = self.livedata.elapsed_secs as f32 / 3600.0;
            self.livedata.avg_vel = self.livedata.elapsed_distance / hours;
        } else {
            self.livedata.avg_vel = 0.0;
        }
    }

    /// Advances the elapsed ride clock by one second and, if a workout is
    /// active, resolves the new target power for the current interval. When
    /// the ride is paused the clock is frozen but the paused duration is
    /// still accrued (so TSS/distance denominators can exclude it).
    pub fn tick_second(&mut self) -> u16 {
        if !self.is_recording() {
            if self.ride == RideState::Paused {
                self.paused_seconds += 1;
            }
            return self.livedata.target_pwr;
        }

        self.livedata.elapsed_secs += 1;
        self.resolve_target();
        // Attribute one second of riding to the current Coggan zone.
        let zone = math::coggan_pwr_model(self.livedata.crnt_pwr, self.userdata.ftp());
        if (1..=7).contains(&zone) {
            let idx = (zone - 1) as usize;
            self.livedata.zone_seconds[idx] += 1;
        }
        self.livedata.target_pwr
    }

    /// Integrates current speed into the accumulated distance (km). No-op when
    /// the ride clock is frozen, so a pause doesn't accrue distance.
    pub fn accumulate_distance(&mut self, dt_s: f64) {
        if !self.is_recording() {
            return;
        }
        self.livedata.elapsed_distance +=
            math::distance_km(self.livedata.crnt_vel as f64, dt_s) as f32;
    }

    /// Populate the Database screen lists (workouts + session history).
    pub fn load_database(&mut self) {
        if self.database.loaded {
            return;
        }
        self.database.workouts = crate::data::list_workout_files(self.userdata.ftp());
        if let Ok(conn) = crate::data::init_db(std::path::Path::new("data/olympus.db"))
            && let Ok(sessions) = crate::data::list_sessions(&conn, 50)
        {
            self.database.sessions = sessions;
        }
        self.database.ensure_selected_in_range();
        self.database.loaded = true;
    }

    /// Open the drill-down view for the currently selected session. Returns
    /// `false` if there is nothing to show (no selection / no samples).
    pub fn open_session_detail(&mut self) -> bool {
        let Some(entry) = self.database.sessions.get(self.database.selected).cloned() else {
            return false;
        };
        let samples = crate::data::init_db(std::path::Path::new("data/olympus.db"))
            .ok()
            .and_then(|conn| crate::data::session_samples(&conn, entry.id).ok())
            .unwrap_or_default();
        self.session_detail = Some(SessionDetail {
            session: entry,
            samples,
        });
        self.screen = Screen::SessionDetail;
        true
    }

    /// Eagerly (once) compute the Stats screen aggregates.
    pub fn load_stats(&mut self) {
        if self.stats.loaded {
            return;
        }
        let ftp = self.userdata.ftp();
        if let Ok(conn) = crate::data::init_db(std::path::Path::new("data/olympus.db"))
            && let Ok(summary) = crate::data::compute_stats(&conn, ftp, 8, 50)
        {
            self.stats.summary = summary;
        }
        self.stats.loaded = true;
    }

    /// Load the workout at `path` into the ride and start it. Returns whether
    /// the file parsed (a missing/bad file leaves the app on the current
    /// screen instead of starting a phantom ride).
    pub fn start_workout_path(&mut self, path: &str) -> bool {
        let path_ref = std::path::Path::new(path);
        let ftp = self.userdata.ftp();
        let workout = if path.to_lowercase().ends_with(".zwo") {
            crate::erg::parse_zwo_workout(path_ref, ftp).ok()
        } else {
            crate::erg::load_erg_workout(path_ref).ok()
        };
        match workout {
            Some(w) => {
                self.set_workout(Some(w));
                self.reset_ride();
                self.start_ride(false);
                true
            }
            None => false,
        }
    }

    /// Load the currently highlighted workout into the ride and return whether
    /// it succeeded (i.e. the ride can start).
    pub fn start_selected_workout(&mut self) -> bool {
        let Some(entry) = self.database.selected_workout() else {
            return false;
        };
        let path = entry.path.clone();
        self.start_workout_path(&path)
    }

    /// Start the Main-screen "suggested today" workout, if one was found.
    pub fn start_suggested_workout(&mut self) -> bool {
        let Some(entry) = self.suggested_workout.clone() else {
            return false;
        };
        self.start_workout_path(&entry.path)
    }

    /// Jump straight to a page from the numbered header shortcuts (1?7).
    fn open_page(&mut self, page: u8) -> Action {
        match page {
            1 => self.screen = Screen::Main,
            2 => self.screen = Screen::Control,
            3 => {
                self.screen = Screen::Database;
                self.load_database();
            }
            4 => self.screen = Screen::MakeWorkout,
            5 => {
                self.refresh_strava();
                self.settings.focus = crate::nav::Focus::Sidebar;
                self.screen = Screen::Settings;
            }
            6 => {
                self.settings.focus = crate::nav::Focus::Sidebar;
                self.screen = Screen::Devices;
            }
            7 => {
                self.load_stats();
                self.screen = Screen::Stats;
            }
            _ => {}
        }
        Action::Continue
    }

    /// Arrow-key menu navigation plus Enter handling for the Main screen.
    fn handle_nav_key(&mut self, key_code: KeyCode) -> Action {
        match key_code {
            KeyCode::Up => {
                self.selections.prev(self.screen);
                Action::Continue
            }
            KeyCode::Down => {
                self.selections.next(self.screen);
                Action::Continue
            }
            KeyCode::Enter => match self.screen {
                Screen::Main => match *self.selections().main() {
                    MainSelection::NewRide => {
                        self.start_ride(true);
                        Action::Continue
                    }
                    MainSelection::Control => {
                        // Navigate to the live panel; the idle screen starts
                        // a ride only when the user asks for one.
                        self.screen = Screen::Control;
                        Action::Continue
                    }
                    MainSelection::Workouts => {
                        self.screen = Screen::Database;
                        self.load_database();
                        Action::Continue
                    }
                    MainSelection::MakeWorkout => {
                        self.screen = Screen::MakeWorkout;
                        Action::Continue
                    }
                    MainSelection::Settings => {
                        self.refresh_strava();
                        self.settings.focus = crate::nav::Focus::Sidebar;
                        self.screen = Screen::Settings;
                        Action::Continue
                    }
                    MainSelection::Devices => {
                        self.settings.focus = crate::nav::Focus::Sidebar;
                        self.screen = Screen::Devices;
                        Action::Continue
                    }
                    MainSelection::Stats => {
                        self.load_stats();
                        self.screen = Screen::Stats;
                        Action::Continue
                    }
                },
                _ => Action::Continue,
            },
            _ => Action::Continue,
        }
    }

    /// Key handling for the Database (workouts + sessions) screen.
    fn handle_database_key(&mut self, key_code: KeyCode) -> Action {
        if !self.database.loaded {
            self.load_database();
        }
        match key_code {
            KeyCode::Up => {
                self.database.move_cursor(-1);
                Action::Continue
            }
            KeyCode::Down => {
                self.database.move_cursor(1);
                Action::Continue
            }
            KeyCode::Left | KeyCode::Tab => {
                self.database.tab = DatabaseTab::Sessions;
                self.database.ensure_selected_in_range();
                Action::Continue
            }
            KeyCode::Right | KeyCode::BackTab => {
                self.database.tab = DatabaseTab::Workouts;
                self.database.ensure_selected_in_range();
                Action::Continue
            }
            KeyCode::Enter => match self.database.tab {
                DatabaseTab::Workouts => {
                    // Start the highlighted workout and move into the Control
                    // panel to ride it.
                    self.start_selected_workout();
                    Action::Continue
                }
                DatabaseTab::Sessions => {
                    // Drill down into the selected ride's details + replay.
                    self.open_session_detail();
                    Action::Continue
                }
            },
            _ => Action::Continue,
        }
    }

    /// Key handling for the session detail drill-down: Esc / Enter / d return
    /// to the Database list; the global m/c/s shortcuts still work.
    fn handle_session_detail_key(&mut self, key_code: KeyCode) -> Action {
        match key_code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Enter => {
                self.screen = Screen::Database;
                Action::Continue
            }
            _ => Action::Continue,
        }
    }

    /// Key handling for the Make Workout builder.
    ///
    /// `Up`/`Down` move through the step table, `Left`/`Right` shorten or
    /// lengthen the selected step, `+`/`-` change its target power, `a` adds a
    /// copy, `x`/`Delete` removes a row, `e` edits the name, and `Enter` starts
    /// a ride with the built schedule. Nothing is saved to disk yet.
    fn handle_make_workout_key(&mut self, key_code: KeyCode) -> Action {
        if self.make_workout.editing_name {
            return match key_code {
                KeyCode::Char(c) => {
                    if self.make_workout.name_draft.chars().count() < 40 {
                        self.make_workout.name_draft.push(c);
                    }
                    Action::Continue
                }
                KeyCode::Backspace => {
                    self.make_workout.name_draft.pop();
                    Action::Continue
                }
                KeyCode::Enter => {
                    self.make_workout.commit_name_edit();
                    Action::Continue
                }
                KeyCode::Esc => {
                    self.make_workout.editing_name = false;
                    Action::Continue
                }
                _ => Action::Continue,
            };
        }

        match key_code {
            KeyCode::Esc => {
                self.screen = Screen::Main;
                Action::Continue
            }
            KeyCode::Up => {
                self.make_workout.move_cursor(-1);
                Action::Continue
            }
            KeyCode::Down => {
                self.make_workout.move_cursor(1);
                Action::Continue
            }
            KeyCode::Left => {
                self.make_workout.adjust_duration(-30);
                Action::Continue
            }
            KeyCode::Right => {
                self.make_workout.adjust_duration(30);
                Action::Continue
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.make_workout
                    .adjust_power(self.settings.erg_step_w as i16);
                Action::Continue
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                self.make_workout
                    .adjust_power(-(self.settings.erg_step_w as i16));
                Action::Continue
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.make_workout.add_step();
                Action::Continue
            }
            KeyCode::Char('x') | KeyCode::Char('X') | KeyCode::Delete => {
                self.make_workout.remove_step();
                Action::Continue
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.make_workout.begin_name_edit();
                Action::Continue
            }
            KeyCode::Enter => {
                let workout = self.make_workout.to_workout();
                self.set_workout(Some(workout));
                self.reset_ride();
                self.start_ride(false);
                Action::Continue
            }
            _ => Action::Continue,
        }
    }

    /// Key handling for the Settings screen — focus-based navigation.
    ///
    /// `Tab`/`Shift+Tab` (and `Left`/`Right`) toggle focus between the left
    /// sidebar (panel list) and the right content pane. Arrow keys then act
    /// only on the focused pane so `Up`/`Down` never ambiguously mean "panel"
    /// vs. "field" — the highlight shows where they will act.
    fn handle_settings_key(&mut self, key_code: KeyCode) -> Action {
        use super::nav::{Focus, SettingsSelection};

        // Editing captures all keys for the draft buffer.
        if self.settings.editing {
            match key_code {
                KeyCode::Char(c) => {
                    let is_numeric = self.settings.field != SettingsField::Name;
                    let mut push = true;
                    if is_numeric {
                        let only_digits_dot = c.is_ascii_digit() || c == '.';
                        if !only_digits_dot || (c == '.' && self.settings.draft.contains('.')) {
                            push = false;
                        }
                    }
                    if push {
                        self.settings.draft.push(c);
                        self.settings.dirty = true;
                    }
                    Action::Continue
                }
                KeyCode::Backspace => {
                    self.settings.draft.pop();
                    self.settings.dirty = true;
                    Action::Continue
                }
                KeyCode::Enter => {
                    let settings = &mut self.settings;
                    let profile = &mut self.userdata.profile;
                    settings.commit_edit(profile);
                    self.settings.dirty = true;
                    if let Err(e) = self.save_profile() {
                        log::error!("failed to save profile: {e}");
                    }
                    Action::Continue
                }
                KeyCode::Esc => {
                    self.settings.cancel_edit();
                    Action::Continue
                }
                _ => Action::Continue,
            }
        } else if self.settings.focus == Focus::Sidebar {
            // Sidebar focused: Up/Down cycles panels, Tab/Right moves focus to
            // content, Enter triggers panel action (or moves into User fields).
            match key_code {
                KeyCode::Up => {
                    self.selections.prev(self.screen);
                    Action::Continue
                }
                KeyCode::Down => {
                    self.selections.next(self.screen);
                    Action::Continue
                }
                KeyCode::Tab | KeyCode::Right => {
                    self.settings.focus = Focus::Content;
                    Action::Continue
                }
                KeyCode::BackTab | KeyCode::Left => {
                    // Already at sidebar — keep focus, but allow wrap as prev panel
                    // for users who expect Left to navigate (backward compat).
                    self.selections.prev(self.screen);
                    Action::Continue
                }
                KeyCode::Enter => match *self.selections.settings() {
                    SettingsSelection::Bluetooth => Action::Scan,
                    SettingsSelection::Strava if self.strava_connected => {
                        let _ = crate::strava::clear_token();
                        self.strava_connected = false;
                        self.strava_status = Some("Strava disconnected.".to_string());
                        Action::Continue
                    }
                    SettingsSelection::User => {
                        // Enter on the User row moves focus into the field list.
                        self.settings.focus = Focus::Content;
                        Action::Continue
                    }
                    _ => Action::Continue,
                },
                KeyCode::Char('c') | KeyCode::Char('C')
                    if *self.selections.settings() == SettingsSelection::Strava =>
                {
                    self.strava_connected = crate::strava::is_connected();
                    Action::Continue
                }
                _ => Action::Continue,
            }
        } else {
            // Content focused.
            let panel = *self.selections.settings();
            match panel {
                SettingsSelection::User => match key_code {
                    KeyCode::Up => {
                        self.settings.field = self.settings.field.prev();
                        Action::Continue
                    }
                    KeyCode::Down => {
                        self.settings.field = self.settings.field.next();
                        Action::Continue
                    }
                    KeyCode::Enter => {
                        let settings = &mut self.settings;
                        let profile = &mut self.userdata.profile;
                        settings.begin_edit(profile);
                        Action::Continue
                    }
                    KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Esc => {
                        self.settings.focus = Focus::Sidebar;
                        Action::Continue
                    }
                    KeyCode::Right => {
                        // cycle to next panel from content as an escape hatch
                        self.selections.next(self.screen);
                        self.settings.focus = Focus::Sidebar;
                        Action::Continue
                    }
                    _ => Action::Continue,
                },
                // Non-User panels: read-only panes plus their own controls.
                _ => match key_code {
                    KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc => {
                        self.settings.focus = Focus::Sidebar;
                        Action::Continue
                    }
                    // Appearance panel: Up/Down cycle themes, Enter saves.
                    KeyCode::Enter if panel == SettingsSelection::Appearance => {
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    KeyCode::Up if panel == SettingsSelection::Appearance => {
                        self.settings.palette_name = self.settings.palette_name.prev();
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    KeyCode::Down if panel == SettingsSelection::Appearance => {
                        self.settings.palette_name = self.settings.palette_name.next();
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    // Preferences panel: Up/Down pick a row, Left/Right (or
                    // Enter) change it.
                    KeyCode::Up if panel == SettingsSelection::Preferences => {
                        let n = PREFERENCES_COUNT;
                        self.settings.pref_cursor = (self.settings.pref_cursor + n - 1) % n;
                        Action::Continue
                    }
                    KeyCode::Down if panel == SettingsSelection::Preferences => {
                        self.settings.pref_cursor =
                            (self.settings.pref_cursor + 1) % PREFERENCES_COUNT;
                        Action::Continue
                    }
                    KeyCode::Left if panel == SettingsSelection::Preferences => {
                        self.adjust_preference(-1);
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    KeyCode::Right | KeyCode::Enter if panel == SettingsSelection::Preferences => {
                        self.adjust_preference(1);
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    // Parameters panel: Left/Right adjust wheel circumference.
                    KeyCode::Left if panel == SettingsSelection::Parameters => {
                        self.settings.wheel_circumference_m =
                            (self.settings.wheel_circumference_m - 0.05).max(1.0);
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    KeyCode::Right if panel == SettingsSelection::Parameters => {
                        self.settings.wheel_circumference_m =
                            (self.settings.wheel_circumference_m + 0.05).min(3.0);
                        let _ = self.persist_settings();
                        Action::Continue
                    }
                    KeyCode::Enter if panel == SettingsSelection::Bluetooth => Action::Scan,
                    KeyCode::Enter
                        if panel == SettingsSelection::Strava && self.strava_connected =>
                    {
                        let _ = crate::strava::clear_token();
                        self.strava_connected = false;
                        self.strava_status = Some("Strava disconnected.".to_string());
                        Action::Continue
                    }
                    KeyCode::Char('c') | KeyCode::Char('C')
                        if panel == SettingsSelection::Strava =>
                    {
                        self.strava_connected = crate::strava::is_connected();
                        Action::Continue
                    }
                    // Panels without a Left/Right control still accept Left as
                    // "back to the sidebar" (Preferences/Parameters consume it
                    // above to change their value).
                    KeyCode::Left => {
                        self.settings.focus = Focus::Sidebar;
                        Action::Continue
                    }
                    _ => Action::Continue,
                },
            }
        }
    }

    /// Adjust the preference under `pref_cursor` by `dir` (-1 / +1). Numeric
    /// rows step, boolean rows toggle.
    fn adjust_preference(&mut self, dir: i16) {
        match self.settings.pref_cursor {
            0 => {
                let step = self.settings.erg_step_w as i16 + dir;
                self.settings.erg_step_w = step.clamp(1, 25) as u16;
            }
            1 => {
                self.settings.control_layout = if dir >= 0 {
                    self.settings.control_layout.next()
                } else {
                    self.settings.control_layout.prev()
                };
            }
            2 => self.settings.auto_upload_strava = !self.settings.auto_upload_strava,
            3 => self.settings.confirm_quit = !self.settings.confirm_quit,
            _ => {}
        }
    }

    /// Nudge the ERG target by `delta` watts (clamped 0..=600). When a workout
    /// is loaded this overrides the schedule for one second; otherwise it just
    /// sets the free-ride target.
    pub fn nudge_target(&mut self, delta: i16) {
        let new = (self.livedata.target_pwr as i16 + delta).clamp(0, 600) as u16;
        self.livedata.target_pwr = new;
        if self.workout.is_some() {
            self.erg_override = Some(new);
        }
    }

    /// Advance the ride clock to the start of the next workout step (jump
    /// past the current one). No-op when no workout is loaded or the last
    /// step is already active.
    pub fn skip_step(&mut self) {
        let Some(w) = &self.workout else {
            return;
        };
        let elapsed = self.livedata.elapsed_secs;
        let next = w
            .steps
            .iter()
            .find(|s| s.start_secs > elapsed)
            .map(|s| s.start_secs);
        if let Some(t) = next {
            self.livedata.elapsed_secs = t;
            self.erg_override = None;
            self.resolve_target();
        }
    }

    /// Move the ride clock back to the start of the previous workout step (or
    /// the beginning of the workout if already on the first step).
    pub fn prev_step(&mut self) {
        let Some(w) = &self.workout else {
            return;
        };
        let elapsed = self.livedata.elapsed_secs;
        let current_idx = w
            .steps
            .iter()
            .position(|s| s.start_secs <= elapsed)
            .unwrap_or(0);
        let prev = if current_idx > 0 {
            w.steps[current_idx - 1].start_secs
        } else {
            0
        };
        self.livedata.elapsed_secs = prev;
        self.erg_override = None;
        self.resolve_target();
    }

    /// Resolve the live ERG target for the current elapsed time. A manual
    /// override (hold mode) takes precedence over the workout schedule.
    fn resolve_target(&mut self) {
        let target = match &self.workout {
            Some(w) => w
                .step_at(self.livedata.elapsed_secs)
                .map(|s| s.target_power)
                .unwrap_or(0),
            None => self.livedata.target_pwr,
        };
        self.livedata.target_pwr = self.erg_override.unwrap_or(target);
    }

    /// Toggle between following the loaded workout's ERG schedule and
    /// holding the trainer at the current target power.
    pub fn toggle_erg_hold(&mut self) {
        if self.workout.is_none() {
            return;
        }
        if self.erg_override.is_some() {
            self.erg_override = None;
        } else {
            self.erg_override = Some(self.livedata.target_pwr);
        }
    }

    /// Key handling for the Devices screen. Up/Down switch between the Trainer
    /// and Heart-Rate-Monitor panels, Enter re-runs the Bluetooth scan (which
    /// reconnects both slots), and Tab toggles which pane is highlighted.
    fn handle_devices_key(&mut self, key_code: KeyCode) -> Action {
        use super::nav::Focus;
        match key_code {
            KeyCode::Up => {
                self.selections.prev(self.screen);
                Action::Continue
            }
            KeyCode::Down => {
                self.selections.next(self.screen);
                Action::Continue
            }
            KeyCode::Tab | KeyCode::Left | KeyCode::Right => {
                self.settings.focus = match self.settings.focus {
                    Focus::Sidebar => Focus::Content,
                    Focus::Content => Focus::Sidebar,
                };
                Action::Continue
            }
            KeyCode::Enter => Action::Scan,
            KeyCode::Char('r') | KeyCode::Char('R') => Action::Scan,
            KeyCode::Esc => {
                if self.settings.focus == Focus::Content {
                    self.settings.focus = Focus::Sidebar;
                } else {
                    self.screen = Screen::Main;
                }
                Action::Continue
            }
            _ => Action::Continue,
        }
    }

    /// Key handling for the Control panel while a ride is in progress:
    /// Space toggles pause/resume on a live ride and starts a fresh ride from
    /// the idle panel; `q` opens the end-of-ride summary, `+/-` nudges ERG by
    /// 5 W, `n` skips to the next step, `p` returns to the previous step,
    /// `e` toggles ERG↔hold.
    fn handle_control_key(&mut self, key_code: KeyCode) -> Action {
        match key_code {
            KeyCode::Char(' ') | KeyCode::Enter => {
                if self.in_ride() {
                    self.toggle_pause();
                } else {
                    self.start_ride(true);
                }
                Action::Continue
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                self.open_summary();
                Action::Continue
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                let step = self.settings.erg_step_w as i16;
                self.nudge_target(step);
                Action::Continue
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                let step = self.settings.erg_step_w as i16;
                self.nudge_target(-step);
                Action::Continue
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.skip_step();
                Action::Continue
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.prev_step();
                Action::Continue
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.toggle_erg_hold();
                Action::Continue
            }
            _ => Action::Continue,
        }
    }

    /// Key handling while the end-of-ride summary dialog is showing.
    fn handle_summary_key(&mut self, key_code: KeyCode) -> Action {
        match key_code {
            KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('y') | KeyCode::Char('Y') => {
                let workout_name = self
                    .workout
                    .as_ref()
                    .and_then(|w| w.name.clone())
                    .or_else(|| self.last_workout_name.clone());
                self.finish_ride(true, workout_name);
                Action::Continue
            }
            KeyCode::Char('d') | KeyCode::Char('D') | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.finish_ride(false, None);
                Action::Continue
            }
            KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Esc => {
                self.resume_from_summary();
                Action::Continue
            }
            _ => Action::Continue,
        }
    }

    pub fn handle_key_press(&mut self, key_code: KeyCode) -> Action {
        // The `?` keybind overlay claims every key while it's open.
        if self.help_open {
            if matches!(key_code, KeyCode::Esc | KeyCode::Char('?') | KeyCode::Enter) {
                self.help_open = false;
            }
            return Action::Continue;
        }

        // If a quit confirmation is showing, only the confirm/cancel keys
        // are honored; everything else is ignored until it's dismissed.
        if self.confirm_quit {
            match key_code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => Action::Quit,
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_quit = false;
                    Action::Continue
                }
                _ => Action::Continue,
            };
        }

        // The FTP update prompt sits above the ride summary and claims Y/N
        // while it's showing (before arriving at Save/Discard handling).
        if let Some(suggested) = self.confirm_ftp {
            match key_code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.apply_ftp_suggestion(suggested);
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_ftp = None;
                }
                _ => {}
            }
            return Action::Continue;
        }

        // Update notice banner (Phase 14) is dismissible with Esc / u.
        if self.update_notice.is_some()
            && matches!(
                key_code,
                KeyCode::Esc | KeyCode::Char('u') | KeyCode::Char('U')
            )
        {
            self.update_notice = None;
            return Action::Continue;
        }

        // The end-of-ride summary dialog grabs focus while it's open.
        if self.ride == RideState::Summary {
            return self.handle_summary_key(key_code);
        }

        // While editing the Make Workout name, printable keys belong to the
        // text buffer instead of the global single-key shortcuts.
        if self.screen == Screen::MakeWorkout && self.make_workout.editing_name {
            return self.handle_make_workout_key(key_code);
        }
        if self.screen == Screen::Settings && self.settings.editing {
            return self.handle_settings_key(key_code);
        }

        // Global screen shortcuts: `1`?`7` jump to the pages listed in the
        // top header, matching the on-screen numbering.
        match key_code {
            KeyCode::Char(c @ '1'..='7') => {
                return self.open_page(c as u8 - b'0');
            }
            KeyCode::Char('g') | KeyCode::Char('G') if self.screen == Screen::Main => {
                self.start_suggested_workout();
                return Action::Continue;
            }
            KeyCode::Char('?') => {
                self.help_open = true;
                return Action::Continue;
            }

            // BREAKS HERE / QUITTING DOESNT WORK PROPERLY
            KeyCode::Char('q') => {
                if self.settings.confirm_quit {
                    self.confirm_quit = true;
                    return Action::Continue;
                } else {
                    return Action::Quit;
                }
            }
            _ => {}
        }

        match self.screen {
            Screen::Settings => self.handle_settings_key(key_code),
            Screen::Devices => self.handle_devices_key(key_code),
            Screen::Database => self.handle_database_key(key_code),
            Screen::Control => self.handle_control_key(key_code),
            Screen::SessionDetail => self.handle_session_detail_key(key_code),
            Screen::MakeWorkout => self.handle_make_workout_key(key_code),
            _ => self.handle_nav_key(key_code),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strap_connected_reflects_strap_name() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        assert!(!app.strap_connected());

        // Trainer + strap both live: the strap reads connected.
        app.ble = BleUiState::Connected;
        app.trainer_name = "Tacx Flux S2".into();
        app.strap_name = "Polar H10".into();
        assert!(app.strap_connected());

        // Dropped strap (driver reports strap: None): falls back to
        // trainer-only HR, and the UI shows no strap.
        app.strap_name.clear();
        assert!(!app.strap_connected());

        // Strap name set but the driver is still scanning: not connected yet.
        app.ble = BleUiState::Scanning;
        app.strap_name = "Polar H10".into();
        assert!(!app.strap_connected());
    }

    #[test]
    fn database_cursor_stays_in_bounds_empty() {
        let mut st = DatabaseState::default();
        st.move_cursor(1);
        st.move_cursor(-1);
        assert_eq!(st.selected, 0);
    }

    #[test]
    fn database_cursor_clamps_at_edges() {
        let mut st = DatabaseState {
            workouts: vec![
                crate::data::WorkoutEntry {
                    name: "a".into(),
                    path: "a.zwo".into(),
                    duration_seconds: 300,
                    tss: 20.0,
                },
                crate::data::WorkoutEntry {
                    name: "b".into(),
                    path: "b.zwo".into(),
                    duration_seconds: 600,
                    tss: 40.0,
                },
                crate::data::WorkoutEntry {
                    name: "c".into(),
                    path: "c.zwo".into(),
                    duration_seconds: 900,
                    tss: 60.0,
                },
            ],
            tab: DatabaseTab::Workouts,
            ..DatabaseState::default()
        };

        st.tab = DatabaseTab::Workouts;
        st.move_cursor(1);
        assert_eq!(st.selected, 1);
        st.move_cursor(5);
        assert_eq!(st.selected, 2);
        st.move_cursor(-10);
        assert_eq!(st.selected, 0);
    }

    #[test]
    fn database_tab_switch_preserves_selection() {
        let mut st = DatabaseState {
            workouts: vec![crate::data::WorkoutEntry {
                name: "x".into(),
                path: "x.zwo".into(),
                duration_seconds: 300,
                tss: 20.0,
            }],
            sessions: vec![crate::data::StoredSession {
                id: 1,
                filename: "f".into(),
                total_distance: 1.0,
                total_calories: 10.0,
                avg_speed: 20.0,
                max_speed: 30.0,
                max_heart_rate: 150,
                avg_heart_rate: 140,
                max_power: 300,
                avg_power: 200,
                recorded_at: "now".into(),
            }],
            ..DatabaseState::default()
        };

        // Move to a valid index, switch tab, ensure it stays clamped.
        st.move_cursor(1);
        st.tab = DatabaseTab::Sessions;
        st.ensure_selected_in_range();

        assert_eq!(st.selected, 0);
    }

    #[test]
    fn settings_fields_wrap() {
        assert_eq!(SettingsField::Name.prev(), SettingsField::MaxHr);
        assert_eq!(SettingsField::MaxHr.next(), SettingsField::Name);
    }

    #[test]
    fn settings_commit_parses_and_clamps() {
        let mut st = SettingsState::default();
        let mut profile = UserProfile::default();

        st.field = SettingsField::Ftp;
        st.draft = "750".into();
        st.commit_edit(&mut profile);
        assert_eq!(profile.ftp, 600); // clamped to max

        st.field = SettingsField::Weight;
        st.draft = "not-a-number".into();
        st.commit_edit(&mut profile);
        assert_eq!(profile.weight, 75.0); // unchanged on parse failure
    }

    /// Renders every screen through the draw multiplexer on an offscreen
    /// terminal. Guards against runtime panics (e.g. empty chart data or
    /// layout clipping) on small `TestBackend` canvases.
    fn smoke_render(screen: Screen, width: u16, height: u16) {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = screen;

        // Give the control panel some graph history so the Chart path runs.
        app.push_power_history();
        app.push_power_history();
        app.push_hr_history();
        app.push_rpm_history();
        app.push_velocity_history();

        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("screen should render without error");
    }

    #[test]
    fn control_screen_renders_small_terminal() {
        smoke_render(Screen::Control, 40, 15);
    }

    #[test]
    fn control_screen_renders_large_terminal() {
        smoke_render(Screen::Control, 120, 40);
    }

    /// Braille graph cells must inherit the palette background. The Chart
    /// widget hands its canvas `Reset` unless a background is set, which
    /// punches black holes through the palette on real terminals.
    #[test]
    fn braille_charts_keep_palette_background() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Control;
        app.ride = RideState::Running;
        app.settings.palette_name = crate::color::PaletteName::CatppuccinLatte;
        app.livedata.crnt_pwr = 220;
        app.livedata.crnt_hr = 142;
        app.livedata.crnt_rpm = 90;
        app.livedata.crnt_vel = 32.5;
        for _ in 0..4 {
            app.push_power_history();
            app.push_hr_history();
            app.push_rpm_history();
            app.push_velocity_history();
        }

        let base = app.settings.palette().base;
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("control screen should render");

        let mut braille = 0;
        for cell in terminal.backend().buffer().content() {
            if cell
                .symbol()
                .chars()
                .next()
                .is_some_and(|c| ('\u{2800}'..='\u{28ff}').contains(&c))
            {
                braille += 1;
                assert_eq!(
                    cell.bg, base,
                    "braille graph cell lost the palette background"
                );
            }
        }
        assert!(
            braille > 0,
            "expected braille graph cells on the control panel"
        );
    }

    #[test]
    fn main_screen_renders() {
        smoke_render(Screen::Main, 80, 24);
    }

    /// The Main screen must keep the pinned menu and numbered header. This
    /// guards against rework accidentally deleting a whole section while the
    /// smoke test still passes on the remaining chrome.
    #[test]
    fn main_screen_keeps_menu_and_header() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("main screen should render");

        let buffer = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }

        assert!(text.contains("MENU"), "pinned menu block missing");
        assert!(text.contains("START NEW RIDE"), "menu items missing");
        assert!(text.contains("MAKE WORKOUT"), "builder entry missing");
        assert!(text.contains("3 Database"), "numbered header missing");
    }

    #[test]
    fn database_screen_renders() {
        smoke_render(Screen::Database, 80, 24);
    }

    #[test]
    fn workouts_tab_renders_subtitle() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.database.tab = DatabaseTab::Workouts;
        app.database.workouts = vec![
            crate::data::WorkoutEntry {
                name: "ftp_test_20min".into(),
                path: "C:\\data\\workouts\\ftp_test_20min.zwo".into(),
                duration_seconds: 2100,
                tss: 62.0,
            },
            crate::data::WorkoutEntry {
                name: "sweet_spot".into(),
                path: "C:\\data\\workouts\\sweet_spot.zwo".into(),
                duration_seconds: 3300,
                tss: 96.0,
            },
        ];

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("workouts tab with subtitles should render");
    }

    #[test]
    fn settings_screen_renders() {
        smoke_render(Screen::Settings, 80, 24);
    }

    #[test]
    fn settings_bluetooth_enter_emits_scan() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Char('5')); // to Settings (Appearance panel by default)
        // Navigate down to Bluetooth: Appearance -> Preferences -> Parameters -> Bluetooth
        app.handle_key_press(KeyCode::Down);
        app.handle_key_press(KeyCode::Down);
        app.handle_key_press(KeyCode::Down);
        assert_eq!(
            *app.selections.settings(),
            crate::nav::SettingsSelection::Bluetooth
        );
        assert_eq!(app.handle_key_press(KeyCode::Enter), Action::Scan);
        // Still on the Bluetooth panel afterwards (no navigation change).
        assert_eq!(
            *app.selections.settings(),
            crate::nav::SettingsSelection::Bluetooth
        );
    }

    #[test]
    fn settings_non_bluetooth_enter_is_continue() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Char('5')); // to Settings (Appearance panel by default)
        // Navigate down to System: Appearance -> Preferences -> Parameters -> Bluetooth -> System
        app.handle_key_press(KeyCode::Down);
        app.handle_key_press(KeyCode::Down);
        app.handle_key_press(KeyCode::Down);
        app.handle_key_press(KeyCode::Down);
        assert_eq!(app.handle_key_press(KeyCode::Enter), Action::Continue);
    }

    #[test]
    fn stats_screen_renders() {
        smoke_render(Screen::Stats, 80, 24);
    }

    #[test]
    fn make_workout_screen_renders() {
        smoke_render(Screen::MakeWorkout, 80, 24);
        // The builder must also survive a cramped terminal.
        smoke_render(Screen::MakeWorkout, 40, 15);
    }

    #[test]
    fn workout_builder_seeds_and_edits() {
        let mut builder = WorkoutBuilder::for_ftp(200);
        assert_eq!(builder.steps.len(), 3);
        assert_eq!(builder.total_seconds(), 900);
        assert!(builder.steps.iter().all(|s| s.target_power >= 40));

        let workout = builder.to_workout();
        assert_eq!(workout.total_seconds, 900);
        assert_eq!(workout.steps.len(), 3);
        assert_eq!(workout.steps[1].start_secs, 300);
        assert_eq!(workout.steps[1].end_secs, 600);
        assert_eq!(workout.steps[2].start_secs, 600);

        builder.add_step();
        assert_eq!(builder.steps.len(), 4);
        for _ in 0..10 {
            builder.remove_step();
        }
        assert_eq!(builder.steps.len(), 1, "builder keeps at least one step");

        builder.adjust_duration(i32::MIN);
        assert_eq!(builder.steps[0].duration_secs, 30);
        builder.adjust_duration(i32::MAX);
        assert_eq!(builder.steps[0].duration_secs, 7200);

        builder.adjust_power(i16::MIN);
        assert_eq!(builder.steps[0].target_power, 0);
        builder.adjust_power(i16::MAX);
        assert_eq!(builder.steps[0].target_power, 1500);
    }

    #[test]
    fn workout_builder_renames() {
        let mut builder = WorkoutBuilder::for_ftp(0);
        builder.begin_name_edit();
        builder.name_draft = "  Threshold 4x8  ".to_string();
        builder.commit_name_edit();
        assert_eq!(builder.name, "Threshold 4x8");
        assert!(!builder.editing_name);

        builder.begin_name_edit();
        builder.name_draft = "   ".to_string();
        builder.commit_name_edit();
        assert_eq!(builder.name, "New Workout");
    }

    #[test]
    fn make_workout_keys_edit_selected_step() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::MakeWorkout;
        let start = app.make_workout().steps[0].target_power;

        app.handle_make_workout_key(KeyCode::Char('+'));
        let step = app.make_workout().steps[0].target_power;
        assert_eq!(step, start + app.settings.erg_step_w);

        app.handle_make_workout_key(KeyCode::Down);
        assert_eq!(app.make_workout().selected, 1);
        app.handle_make_workout_key(KeyCode::Right);
        assert_eq!(app.make_workout().steps[1].duration_secs, 330);

        app.handle_make_workout_key(KeyCode::Char('a'));
        assert_eq!(app.make_workout().steps.len(), 4);
        app.handle_make_workout_key(KeyCode::Delete);
        assert_eq!(app.make_workout().steps.len(), 3);

        app.handle_make_workout_key(KeyCode::Esc);
        assert_eq!(app.screen, Screen::Main);
    }

    #[test]
    fn session_detail_screen_renders_empty() {
        // No detail loaded: the fallback placeholder must still render.
        smoke_render(Screen::SessionDetail, 80, 24);
    }

    #[test]
    fn session_detail_renders_with_samples() {
        use crate::data::{Sample, StoredSession};
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        let samples: Vec<Sample> = (0..600)
            .map(|t| Sample {
                t,
                power: 200,
                cadence: 90,
                heart_rate: 150,
                speed: 8.33,
            })
            .collect();
        app.session_detail = Some(SessionDetail {
            session: StoredSession {
                id: 1,
                filename: "ride.fit".into(),
                total_distance: 10.0,
                total_calories: 300.0,
                avg_power: 200,
                max_power: 250,
                avg_heart_rate: 150,
                max_heart_rate: 170,
                ..Default::default()
            },
            samples,
        });
        app.screen = Screen::SessionDetail;

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("detail screen with chart should render");
    }

    #[test]
    fn session_detail_esc_returns_to_database() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::SessionDetail;
        assert_eq!(app.handle_key_press(KeyCode::Esc), Action::Continue);
        assert_eq!(app.screen, Screen::Database);
    }

    #[test]
    fn quit_confirmation_flow() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        // Drive the Main menu down to "Quit" and press Enter.
        for _ in 0..(MainSelection::ALL.len() - 1) {
            app.handle_key_press(KeyCode::Down);
        }
        assert_eq!(app.handle_key_press(KeyCode::Enter), Action::Continue);
        assert!(app.confirm_quit);

        // 'y' confirms and returns Quit.
        assert_eq!(app.handle_key_press(KeyCode::Char('y')), Action::Quit);

        // 'n' / Esc dismiss and do NOT quit.
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        for _ in 0..(MainSelection::ALL.len() - 1) {
            app.handle_key_press(KeyCode::Down);
        }
        app.handle_key_press(KeyCode::Enter);
        assert_eq!(app.handle_key_press(KeyCode::Char('n')), Action::Continue);
        assert!(!app.confirm_quit);
    }

    #[test]
    fn new_ride_from_main_starts_on_control() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        // Select "New Ride" (index 0) and press Enter.
        app.handle_key_press(KeyCode::Enter);
        assert_eq!(app.ride, RideState::Running);
        assert_eq!(app.screen, Screen::Control);
        assert!(app.is_recording());
    }

    #[test]
    fn pause_freezes_ride_and_resume_restarts() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter); // start ride
        assert!(app.is_recording());

        // Pause via space.
        app.handle_key_press(KeyCode::Char(' '));
        assert_eq!(app.ride, RideState::Paused);
        assert!(!app.is_recording());

        // The clock must not advance while paused.
        let before = app.livedata.elapsed_secs;
        app.tick_second();
        assert_eq!(app.livedata.elapsed_secs, before);

        // Resume via space.
        app.handle_key_press(KeyCode::Char(' '));
        assert_eq!(app.ride, RideState::Running);
        assert!(app.is_recording());
        app.tick_second();
        assert_eq!(app.livedata.elapsed_secs, before + 1);
    }

    #[test]
    fn summary_save_sets_pending_and_returns_to_main() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter); // start ride
        app.tick_second();
        app.handle_key_press(KeyCode::Char('q')); // open summary
        assert_eq!(app.ride, RideState::Summary);

        app.handle_key_press(KeyCode::Char('s')); // save
        assert_eq!(app.pending_save, Some(true));
        assert_eq!(app.ride, RideState::Idle);
        assert_eq!(app.screen, Screen::Main);
    }

    #[test]
    fn summary_discard_clears_and_returns_to_main() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter);
        app.tick_second();
        app.handle_key_press(KeyCode::Char('q'));
        assert_eq!(app.ride, RideState::Summary);

        app.handle_key_press(KeyCode::Char('d')); // discard
        assert_eq!(app.pending_save, Some(false));
        assert_eq!(app.ride, RideState::Idle);
        assert_eq!(app.screen, Screen::Main);
    }

    #[test]
    fn summary_resume_returns_to_ride() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter);
        app.tick_second();
        app.handle_key_press(KeyCode::Char('q'));
        assert_eq!(app.ride, RideState::Summary);

        app.handle_key_press(KeyCode::Esc);
        assert_eq!(app.ride, RideState::Running);
        assert!(app.is_recording());
    }

    #[test]
    fn ride_does_not_record_when_leaving_control() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter); // start ride, on Control
        assert!(app.is_recording());
        // Leave to Main; recording must stop even though ride is "running".
        app.handle_key_press(KeyCode::Char('1'));
        assert_eq!(app.screen, Screen::Main);
        assert!(!app.is_recording());
    }

    #[test]
    fn summary_renders() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter);
        app.push_power_history();
        app.push_power_history();
        app.push_hr_history();
        app.push_rpm_history();
        app.push_velocity_history();
        app.recompute_metrics(200, 1.0);
        app.handle_key_press(KeyCode::Char('q'));

        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("summary overlay should render");

        // The Phase 5 export hint must be visible on the summary dialog.
        let buffer = terminal.backend().buffer();
        let text: String = buffer
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(
            text.contains("data/.fit/ride_*.fit")
                && text.contains("Garmin")
                && text.contains("Strava"),
            "export hint missing from summary dialog"
        );
    }

    #[test]
    fn ftp_suggestion_from_full_history() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        // A 20-min test (1200 samples) where the rider averaged 240 W.
        app.power_history = vec![240u64; 1200];
        assert_eq!(app.ftp_suggestion(), Some(228));
    }

    #[test]
    fn ftp_suggestion_absent_for_short_or_weak_rides() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        // Too short to fill a 20-min window (rolling mean returns 0).
        app.power_history = vec![240u64; 100];
        assert_eq!(app.ftp_suggestion(), None);
        // Full history but no improvement worth prompting about.
        app.power_history = vec![200u64; 1200];
        assert_eq!(app.ftp_suggestion(), None);
    }

    #[test]
    fn ramp_test_suggestion_uses_best60_times_075() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        let mut ramp = tiny_workout();
        ramp.is_ramp_test = true;
        app.set_workout(Some(ramp));

        // Ramp ride: easy warmup, then a final minute peaking at 320 W.
        app.power_history = vec![150u64; 300];
        app.power_history.extend(vec![320u64; 60]);
        app.power_history.extend(vec![320u64; 20]);

        // 320 × 0.75 = 240, clears 200 + 5 → prompt fires.
        assert_eq!(
            app.ftp_estimate(),
            Some(FTPEstimate {
                window_seconds: 60,
                best_power: 320,
                multiplier: 0.75,
            })
        );
        assert_eq!(app.ftp_suggestion(), Some(240));
    }

    #[test]
    fn ramp_test_suggestion_absent_without_a_full_minute() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        let mut ramp = tiny_workout();
        ramp.is_ramp_test = true;
        app.set_workout(Some(ramp));

        // Under a minute of samples never fills a 60-s window.
        app.power_history = vec![320u64; 45];
        assert_eq!(app.ftp_estimate(), None);
        assert_eq!(app.ftp_suggestion(), None);
    }

    #[test]
    fn non_ramp_workout_keeps_best20_formula() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        app.set_workout(Some(tiny_workout())); // not a ramp test

        app.power_history = vec![240u64; 1200];
        assert_eq!(
            app.ftp_estimate(),
            Some(FTPEstimate {
                window_seconds: 1200,
                best_power: 240,
                multiplier: 0.95,
            })
        );
        assert_eq!(app.ftp_suggestion(), Some(228));
    }

    #[test]
    fn onboarding_hint_guides_new_rider_until_history_exists() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let buffer_text = |app: &App| -> String {
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            terminal
                .draw(|frame| crate::render::draw(frame, app))
                .expect("main screen should render");
            terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|c| c.symbol())
                .collect::<String>()
        };

        // Fresh install: no history, no trainer → the hint points at the ramp.
        let fresh = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        let text = buffer_text(&fresh);
        assert!(text.contains("NEW RIDER"), "onboarding hint missing");
        assert!(text.contains("Ramp Test"), "onboarding hint missing");

        // After the first saved ride the hint is gone.
        let mut ridden = fresh;
        ridden.has_ride_history = true;
        let text = buffer_text(&ridden);
        assert!(
            !text.contains("NEW RIDER"),
            "hint should vanish once history exists"
        );
    }

    #[test]
    fn ftp_prompt_y_applies_n_dismisses() {
        // The prompt persists via `save_profile()`, which targets the real
        // `data/user/profile.json`; back it up and restore it afterwards so
        // the test leaves the rider's profile untouched.
        let profile_path = std::path::Path::new(crate::data::PROFILE_PATH);
        let original = std::fs::read(profile_path).ok();
        struct Restore(std::path::PathBuf, Option<Vec<u8>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                match &self.1 {
                    Some(bytes) => std::fs::write(&self.0, bytes).ok(),
                    None => std::fs::remove_file(&self.0).ok(),
                };
            }
        }
        let _guard = Restore(profile_path.to_path_buf(), original);

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        app.confirm_ftp = Some(228);
        app.ride = RideState::Summary;

        app.handle_key_press(KeyCode::Char('y'));
        assert_eq!(app.userdata.profile.ftp, 228);
        assert_eq!(app.confirm_ftp, None);
        // Summary dialog is still up for Save/Discard.
        assert_eq!(app.ride, RideState::Summary);

        // 'n' leaves the profile untouched and dismisses the prompt.
        app.confirm_ftp = Some(240);
        app.handle_key_press(KeyCode::Char('n'));
        assert_eq!(app.userdata.profile.ftp, 228);
        assert_eq!(app.confirm_ftp, None);
    }

    #[test]
    fn ftp_prompt_overlay_renders() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.userdata.profile.ftp = 200;
        app.ride = RideState::Summary;
        app.confirm_ftp = Some(228);

        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("FTP prompt overlay should render");
    }

    #[test]
    fn help_overlay_toggles_and_blocks_keys() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));

        // '?' opens; most recent globals still pass through before it opens.
        app.handle_key_press(KeyCode::Char('?'));
        assert!(app.help_open);
        // While open, all keys are swallowed (1 doesn't navigate).
        app.handle_key_press(KeyCode::Char('1'));
        assert_eq!(app.screen, Screen::Main); // unchanged default
        // Any of Esc / '?' / Enter dismisses.
        app.handle_key_press(KeyCode::Esc);
        assert!(!app.help_open);
    }

    #[test]
    fn help_overlay_renders() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Control;
        app.help_open = true;

        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("help overlay should render");

        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect::<String>();
        assert!(
            text.contains("pause / resume") && text.contains("Database"),
            "help overlay content missing"
        );
    }

    #[test]
    fn confirm_quit_overlay_renders() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.confirm_quit = true;

        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("confirm quit overlay should render");
    }

    // ------------------------------------------------------------------
    // Phase 1 — ride-control keys (handle_control_key).
    // ------------------------------------------------------------------

    /// Build a tiny 2-step workout (200 W for 60 s, then 100 W for 60 s).
    fn tiny_workout() -> crate::erg::Workout {
        use crate::erg::ErgTarget;
        crate::erg::Workout::from_targets(&[
            ErgTarget {
                target_power: 200,
                duration_seconds: 60,
                rest_power: 0,
                rest_duration: 0,
            },
            ErgTarget {
                target_power: 100,
                duration_seconds: 60,
                rest_power: 0,
                rest_duration: 0,
            },
        ])
    }

    #[test]
    fn erg_nudge_applies_and_clamps() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.set_workout(Some(tiny_workout()));
        app.handle_key_press(KeyCode::Enter); // start ride, on Control
        app.livedata.target_pwr = 200;

        // `+` raises the ERG target by 5 W and overrides the schedule.
        app.handle_key_press(KeyCode::Char('+'));
        assert_eq!(app.livedata.target_pwr, 205);
        assert_eq!(app.erg_override, Some(205));

        // `-` lowers it by 5 W.
        app.handle_key_press(KeyCode::Char('-'));
        assert_eq!(app.livedata.target_pwr, 200);

        // Nudges clamp at the 0..=600 range.
        app.livedata.target_pwr = 0;
        app.handle_key_press(KeyCode::Char('-'));
        assert_eq!(app.livedata.target_pwr, 0);

        app.livedata.target_pwr = 600;
        app.handle_key_press(KeyCode::Char('+'));
        assert_eq!(app.livedata.target_pwr, 600);
    }

    #[test]
    fn erg_nudge_is_noop_without_a_ride() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.livedata.target_pwr = 150;
        app.handle_key_press(KeyCode::Char('+'));
        assert_eq!(app.livedata.target_pwr, 150);
        assert_eq!(app.erg_override, None);
    }

    #[test]
    fn skip_advances_step_and_clears_override() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.set_workout(Some(tiny_workout()));
        app.handle_key_press(KeyCode::Enter); // start ride

        // Ride is on step 1 (start_secs 0, end_secs 60). Skip to step 2.
        app.handle_key_press(KeyCode::Char('n'));
        assert_eq!(app.livedata.elapsed_secs, 60);
        assert_eq!(app.livedata.target_pwr, 100);
        assert_eq!(app.erg_override, None);

        // Skipping past the final step leaves the clock at the last step.
        app.handle_key_press(KeyCode::Char('n'));
        assert_eq!(app.livedata.elapsed_secs, 60);
    }

    #[test]
    fn prev_step_goes_back_to_previous_step() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.set_workout(Some(tiny_workout()));
        app.handle_key_press(KeyCode::Enter); // start ride

        // Advance into step 2, then jump back to step 1.
        app.livedata.elapsed_secs = 75;
        app.handle_key_press(KeyCode::Char('p'));
        assert_eq!(app.livedata.elapsed_secs, 0);
        assert_eq!(app.livedata.target_pwr, 200);
    }

    #[test]
    fn toggle_erg_hold_switches_override() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.set_workout(Some(tiny_workout()));
        app.handle_key_press(KeyCode::Enter); // start ride
        app.livedata.target_pwr = 200;

        // `e` locks the trainer at the current target (hold mode).
        app.handle_key_press(KeyCode::Char('e'));
        assert_eq!(app.erg_override, Some(200));

        // `e` again releases back to the workout schedule.
        app.handle_key_press(KeyCode::Char('e'));
        assert_eq!(app.erg_override, None);
    }

    #[test]
    fn toggle_erg_hold_is_noop_without_workout() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter); // start ride, free ride
        app.livedata.target_pwr = 150;
        app.handle_key_press(KeyCode::Char('e'));
        assert_eq!(app.erg_override, None);
    }

    #[test]
    fn paused_seconds_excluded_from_ride_time() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter); // start ride
        assert!(app.is_recording());

        // Pause for 3 seconds; the clock must freeze but paused_seconds accrues.
        app.handle_key_press(KeyCode::Char(' '));
        for _ in 0..3 {
            app.tick_second();
        }
        assert_eq!(app.paused_seconds, 3);
        assert_eq!(app.livedata.elapsed_secs, 0);

        // Resume: the clock advances again, paused_seconds stays frozen.
        app.handle_key_press(KeyCode::Char(' '));
        app.tick_second();
        app.tick_second();
        assert_eq!(app.livedata.elapsed_secs, 2);
        assert_eq!(app.paused_seconds, 3);
    }

    #[test]
    fn tss_frozen_during_pause() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter); // start ride
        app.push_power_history();
        app.recompute_metrics(200, 1.0);
        let tss_before = app.livedata.tss;

        // Pause; the ride clock must not move so the TSS denominator
        // (`elapsed_secs`) never includes paused time.
        app.handle_key_press(KeyCode::Char(' '));
        for _ in 0..5 {
            app.tick_second();
        }
        assert_eq!(app.paused_seconds, 5);
        assert_eq!(app.livedata.elapsed_secs, 0);
        assert_eq!(app.livedata.tss, tss_before);
    }

    #[test]
    fn control_screen_renders() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.handle_key_press(KeyCode::Enter);
        app.push_power_history();
        app.push_hr_history();
        app.push_rpm_history();
        app.push_velocity_history();
        app.recompute_metrics(200, 1.0);

        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("control panel should render");
    }

    #[test]
    fn settings_state_roundtrips_preferences() {
        let mut st = SettingsState::default();
        assert_eq!(st.erg_step_w, 5);
        assert!(st.auto_upload_strava);
        assert!(st.confirm_quit);

        st.palette_name = crate::color::PaletteName::Nord;
        st.wheel_circumference_m = 1.75;
        st.erg_step_w = 10;
        st.auto_upload_strava = false;
        st.confirm_quit = false;

        let s = st.to_settings();
        assert_eq!(s.palette, crate::color::PaletteName::Nord);
        assert!((s.wheel_circumference_m - 1.75).abs() < 1e-6);
        assert_eq!(s.erg_step_w, 10);
        assert!(!s.auto_upload_strava);
        assert!(!s.confirm_quit);
    }

    #[test]
    fn adjust_preference_steps_and_toggles() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.settings.erg_step_w = 5;
        app.settings.pref_cursor = 0;

        app.adjust_preference(1);
        assert_eq!(app.settings.erg_step_w, 6);
        app.adjust_preference(-1);
        assert_eq!(app.settings.erg_step_w, 5);

        // Clamps at the documented 1..=25 W range.
        app.settings.erg_step_w = 25;
        app.adjust_preference(1);
        assert_eq!(app.settings.erg_step_w, 25);
        app.settings.erg_step_w = 1;
        app.adjust_preference(-1);
        assert_eq!(app.settings.erg_step_w, 1);

        // Control layout cycles.
        app.settings.pref_cursor = 1;
        let before_layout = app.settings.control_layout;
        app.adjust_preference(1);
        assert_ne!(app.settings.control_layout, before_layout);
        app.adjust_preference(-1);
        assert_eq!(app.settings.control_layout, before_layout);

        app.settings.pref_cursor = 2;
        app.settings.auto_upload_strava = true;
        app.adjust_preference(1);
        assert!(!app.settings.auto_upload_strava);

        app.settings.pref_cursor = 3;
        app.settings.confirm_quit = true;
        app.adjust_preference(1);
        assert!(!app.settings.confirm_quit);
    }

    #[test]
    fn erg_nudge_uses_configured_step() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Control;
        app.settings.erg_step_w = 10;
        app.livedata.target_pwr = 100;

        app.handle_key_press(KeyCode::Char('+'));
        assert_eq!(app.livedata.target_pwr, 110);
        app.handle_key_press(KeyCode::Char('-'));
        assert_eq!(app.livedata.target_pwr, 100);
    }

    #[test]
    fn quit_confirmation_respects_preference() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Main;

        // Preference on: quitting opens the confirm dialog instead of exiting.
        app.settings.confirm_quit = true;
        assert_eq!(app.handle_key_press(KeyCode::Enter), Action::Continue);
        assert!(app.confirm_quit);

        // Preference off: quitting is immediate.
        app.confirm_quit = false;
        app.settings.confirm_quit = false;
        assert_eq!(app.handle_key_press(KeyCode::Enter), Action::Quit);
    }

    #[test]
    fn devices_screen_keys() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Devices;
        app.settings.focus = crate::nav::Focus::Sidebar;

        // Up/Down switch between the Trainer and HRM panels.
        app.handle_key_press(KeyCode::Down);
        assert_eq!(
            *app.selections().devices(),
            crate::nav::DevicesSelection::HRMs
        );
        app.handle_key_press(KeyCode::Down);
        assert_eq!(
            *app.selections().devices(),
            crate::nav::DevicesSelection::Trainers
        );

        // Enter asks the driver to re-scan.
        assert_eq!(app.handle_key_press(KeyCode::Enter), Action::Scan);

        // Esc from the sidebar returns to Main.
        app.handle_key_press(KeyCode::Esc);
        assert_eq!(app.screen, Screen::Main);
    }

    #[test]
    fn devices_and_preferences_render() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Devices;
        app.discovered_devices = vec![
            crate::ble::DiscoveredDevice {
                name: "Tacx Flux S2".into(),
                role: crate::ble::DeviceRole::Trainer,
                address: "AA:BB:CC:DD:EE:01".into(),
            },
            crate::ble::DiscoveredDevice {
                name: "Polar H10".into(),
                role: crate::ble::DeviceRole::Strap,
                address: "AA:BB:CC:DD:EE:02".into(),
            },
        ];
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("devices screen should render");

        // Settings -> Preferences (second sidebar entry).
        app.screen = Screen::Settings;
        app.settings.focus = crate::nav::Focus::Sidebar;
        app.handle_key_press(KeyCode::Down);
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("preferences panel should render");
    }

    #[test]
    fn number_keys_jump_to_pages() {
        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.screen = Screen::Main;
        app.handle_key_press(KeyCode::Char('6'));
        assert_eq!(app.screen, Screen::Devices);
        app.handle_key_press(KeyCode::Char('4'));
        assert_eq!(app.screen, Screen::MakeWorkout);
        app.handle_key_press(KeyCode::Char('1'));
        assert_eq!(app.screen, Screen::Main);
    }

    #[test]
    fn system_panel_and_overlays_render_with_theme() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = App::new(LiveData::new(), UserData::new(UserProfile::default()));
        app.settings.palette_name = crate::color::PaletteName::CatppuccinLatte;
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();

        // System is the fifth Settings sidebar entry (Appearance -> ... -> System).
        app.screen = Screen::Settings;
        app.settings.focus = crate::nav::Focus::Sidebar;
        for _ in 0..4 {
            app.handle_key_press(KeyCode::Down);
        }
        assert_eq!(
            *app.selections().settings(),
            crate::nav::SettingsSelection::System
        );
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("system panel should render");

        // Overlays must honour the selected theme (no panic, correct app wiring).
        app.help_open = true;
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("help overlay should render");
        app.help_open = false;
        app.confirm_quit = true;
        terminal
            .draw(|frame| crate::render::draw(frame, &app))
            .expect("quit dialog should render");
    }
}
