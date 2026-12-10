/*
* Rendering.rs is responsible for rendering the Olympus interface and its pages.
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
* along with this program. If not, see http://www.gnu.org/licenses.
*/

use super::app::{App, BleUiState, DatabaseTab, RideState, Screen, SettingsField};
use super::ble::DeviceRole;
use super::color::{Palette, PaletteName};
use super::data;
use super::math::{coggan_pwr_model, zone2color};
use super::nav::{DevicesSelection, Focus, MainSelection, SettingsSelection};
use super::strava;
use tui_big_text::{BigText, PixelSize};

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Flex, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Axis, Block, BorderType, Borders, Chart, Clear, Dataset, Gauge, GraphType, Paragraph, Wrap,
};

// ====================================
// --------- Helper Functions ---------
// ====================================

/// Convert the tail of a sample history into (x, y) points for a line chart,
/// keeping at most `max_points` so the visible line stays current and
/// readable instead of compressing the whole ride into a few columns.
fn tail_points<F>(vals: &[f64], max_points: usize, map: F) -> Vec<(f64, f64)>
where
    F: Fn(f64) -> f64,
{
    let n = vals.len().min(max_points);
    let start = vals.len().saturating_sub(n);
    vals[start..]
        .iter()
        .enumerate()
        .map(|(i, &v)| (i as f64, map(v)))
        .collect()
}

/// Build a braille line chart rendered onto the given rectangle.
fn line_chart<'a>(
    points: &'a [(f64, f64)],
    color: Color,
    palette: &Palette,
    max_y: f64,
) -> Chart<'a> {
    let dataset = Dataset::default()
        .marker(Marker::Braille)
        .graph_type(GraphType::Line)
        .style(Style::default().fg(color))
        .data(points);
    let x_axis = Axis::default()
        .style(Style::default().fg(palette.muted))
        .bounds([0.0, (points.len() as f64).max(1.0) - 1.0]);
    let y_axis = Axis::default()
        .style(Style::default().fg(palette.muted))
        .bounds([0.0, max_y]);
    Chart::new(vec![dataset]).x_axis(x_axis).y_axis(y_axis)
}

/// Center a box that is `percent_x` x `percent_y` (as a percentage of `area`)
/// in the middle of the screen, for overlays/dialogs.
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vert: [Rect; 3] = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .flex(Flex::Center)
    .areas(area);
    let horiz: [Rect; 3] = Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .flex(Flex::Center)
    .areas(vert[1]);
    horiz[1]
}

/// Draw the `?` keybind reference overlay.
fn render_help(frame: &mut Frame, area: Rect, app: &App) {
    let palette = app.settings.palette();
    let text = palette.text;
    let muted = palette.muted;
    let accent = palette.accent;
    let popup = centered_rect(90, 90, area);
    frame.render_widget(Clear, popup);
    let key = |k: &str, d: &str| {
        Line::from(vec![
            Span::styled(format!("{k:<16}"), Style::default().fg(text)),
            Span::styled(d.to_string(), Style::default().fg(text)),
        ])
    };
    let section = |title: &str| {
        Line::from(Span::styled(
            format!("{title} "),
            Style::default().fg(text).add_modifier(Modifier::BOLD),
        ))
    };
    let spacer = || Line::from(" ");

    // Two columns so the reference fits typical 24-row terminals without
    // clipping, and stays readable on wide ones.
    let left = vec![
        section("Global"),
        key("m", "Main menu"),
        key("c", "Control panel"),
        key("d", "Database"),
        key("s", "Settings"),
        key("b", "Devices"),
        key("w", "Make Workout"),
        key("g", "start suggested (Main)"),
        key("?", "close this help"),
        spacer(),
        section("Ride — Control panel"),
        key("Space / Enter", "pause / resume"),
        key("Q", "finish ride — summary"),
        key("+ / -", "ERG target ± step"),
        key("n / p", "next / previous step"),
        key("e", "toggle ERG / hold"),
        spacer(),
        section("Ride summary"),
        key("S / Y", "save session"),
        key("D / N", "discard session"),
        key("R / Esc", "resume ride"),
    ];
    let right = vec![
        section("Settings — focus nav"),
        key("Tab / Right", "sidebar → content"),
        key("Shift+Tab / Left", "content → sidebar"),
        key("Up / Down", "move in pane"),
        key("Enter", "scan / edit / toggle"),
        spacer(),
        section("Settings — Preferences"),
        key("Up / Down", "select row"),
        key("Left / Right", "change value"),
        spacer(),
        section("Devices"),
        key("Up / Down", "Trainer ↔ Heart rate"),
        key("Tab / Left / Right", "toggle focus"),
        key("Enter / r", "re-scan"),
        key("Esc", "back to Main"),
        spacer(),
        Line::from(Span::styled(
            "Stats recompute from saved rides; accept an FTP suggestion from the summary to keep zones fresh.",
            Style::default().fg(muted),
        )),
    ];

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Keybinds ")
        .border_style(Style::default().fg(accent));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let inner = inner.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });
    let [left_area, right_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(inner);
    frame.render_widget(Paragraph::new(left), left_area);
    frame.render_widget(Paragraph::new(right), right_area);
}

/// Draw the "are you sure you want to quit?" confirmation dialog.
fn render_confirm_quit(frame: &mut Frame, area: Rect, app: &App) {
    let palette = app.settings.palette();
    let text = palette.text;
    let muted = palette.muted;
    let accent_red = palette.red;
    let popup = centered_rect(44, 26, area);
    frame.render_widget(Clear, popup);
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "Are you sure you want to quit?",
            Style::default().fg(text).add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Center),
        Line::from(""),
        Line::from(Span::styled(
            "Any unsaved ride data will be lost.",
            Style::default().fg(muted),
        ))
        .alignment(Alignment::Center),
        Line::from(""),
        Line::from(vec![
            Span::styled("[ Y ] Yes", Style::default().fg(accent_red)),
            Span::from("     "),
            Span::styled("[ N / Esc ] No", Style::default().fg(text)),
        ])
        .alignment(Alignment::Center),
        Line::from(""),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Quit ")
                    .border_style(Style::default().fg(accent_red)),
            )
            .alignment(Alignment::Center),
        popup,
    );
}

/// Draw the end-of-ride summary dialog (Save / Discard / Resume).
fn render_summary(frame: &mut Frame, app: &App, area: Rect) {
    let d = &app.livedata;
    let h = d.elapsed_secs / 3600;
    let m = (d.elapsed_secs / 60) % 60;
    let s = d.elapsed_secs % 60;
    let avg_speed = if d.elapsed_secs > 0 {
        d.elapsed_distance / (d.elapsed_secs as f32 / 3600.0)
    } else {
        0.0
    };
    let popup = centered_rect(68, 62, area);
    frame.render_widget(Clear, popup);

    // --- Theme (Palette-driven) ---
    let palette = app.settings.palette();
    let accent_blue = palette.accent;
    let muted = palette.muted;
    let text = palette.text;
    let accent_yellow = palette.yellow;

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Ride Summary ")
        .border_style(Style::default().fg(accent_blue));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let [summary_area, hint_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(4)]).areas(inner);

    let lines = vec![
        Line::from(Span::styled(
            " Ride complete — save your session?",
            Style::default()
                .fg(accent_blue)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("Time:     ", Style::default().fg(muted)),
            Span::raw(format!("{h:02}:{m:02}:{s:02}")),
            Span::styled("    Distance: ", Style::default().fg(muted)),
            Span::raw(format!("{:.2} km", d.elapsed_distance)),
        ]),
        Line::from(vec![
            Span::styled("Avg Pwr:  ", Style::default().fg(muted)),
            Span::raw(format!("{} W", d.avg_pwr)),
            Span::styled("    Max Pwr:  ", Style::default().fg(muted)),
            Span::raw(format!("{} W", d.max_pwr)),
        ]),
        Line::from(vec![
            Span::styled("Avg HR:   ", Style::default().fg(muted)),
            Span::raw(format!("{} bpm", d.avg_hr)),
            Span::styled("    Max HR:   ", Style::default().fg(muted)),
            Span::raw(format!("{} bpm", d.max_hr)),
        ]),
        Line::from(vec![
            Span::styled("Avg Spd:  ", Style::default().fg(muted)),
            Span::raw(format!("{avg_speed:.1} km/h")),
            Span::styled("    Max Spd:  ", Style::default().fg(muted)),
            Span::raw(format!("{:.1} km/h", d.max_vel)),
        ]),
        Line::from(vec![
            Span::styled("Calories: ", Style::default().fg(muted)),
            Span::raw(format!("{:.0} kcal", d.calories)),
            Span::styled("    TSS: ", Style::default().fg(muted)),
            Span::raw(format!("{:.0}", d.tss)),
        ]),
        Line::from(vec![
            Span::styled("NP:       ", Style::default().fg(muted)),
            Span::raw(format!("{:.0} W", d.normalized_pwr)),
            Span::styled("    IF: ", Style::default().fg(muted)),
            Span::raw(format!("{:.2}", d.ifac)),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Left),
        summary_area,
    );

    let hints = vec![
        Line::from(Span::styled(
            "[S / Y] Save    [D / N] Discard    [R / Esc] Resume",
            Style::default().fg(accent_yellow),
        ))
        .alignment(Alignment::Center),
        Line::from(Span::styled(
            "Save writes a .fit file + session history.",
            Style::default().fg(muted),
        ))
        .alignment(Alignment::Center),
        Line::from(Span::styled(
            "FIT ready at data/.fit/ride_*.fit — drag to Garmin Connect (auto-syncs to Strava).",
            Style::default().fg(muted),
        ))
        .alignment(Alignment::Center),
    ];
    frame.render_widget(
        Paragraph::new(hints)
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Center),
        hint_area,
    );

    // FTP suggestion prompt (rides on top of the summary dialog).
    if let Some(suggested) = app.confirm_ftp {
        let estimate = app.ftp_estimate();
        let (window_label, best, multiplier) = match estimate {
            Some(e) if e.window_seconds == 60 => ("best 60-s power", e.best_power, e.multiplier),
            Some(e) => ("best 20-min power", e.best_power, e.multiplier),
            None => ("best power", 0, 0.0),
        };
        let coach = if estimate.is_some_and(|e| e.window_seconds == 60) {
            "Hold close to your max through the final ramp minutes — FTP = 75% of your best minute."
        } else {
            "Start the 20-min FTP test at current FTP; the trainer ERG will hold it."
        };
        let popup = centered_rect(52, 30, area);
        frame.render_widget(Clear, popup);
        let ftp_lines = vec![
            Line::from(""),
            Line::from(Span::styled(
                "FTP suggestion",
                Style::default()
                    .fg(accent_blue)
                    .add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Center),
            Line::from(""),
            Line::from(Span::styled(
                format!(
                    "{window_label} ≈ {} W  →  {} W (× {multiplier:.2})",
                    best, suggested
                ),
                Style::default().fg(text),
            ))
            .alignment(Alignment::Center),
            Line::from(Span::styled(
                format!("Current FTP: {} W", &app.userdata().profile.ftp),
                Style::default().fg(muted),
            ))
            .alignment(Alignment::Center),
            Line::from(""),
            Line::from(Span::styled(coach, Style::default().fg(muted)))
                .alignment(Alignment::Center),
            Line::from(""),
            Line::from(Span::styled(
                format!(
                    "[ Y ] Update FTP    [ N / Esc ] Keep {} W",
                    &app.userdata().profile.ftp
                ),
                Style::default().fg(accent_yellow),
            ))
            .alignment(Alignment::Center),
            Line::from(""),
        ];
        frame.render_widget(
            Paragraph::new(ftp_lines)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .title(" Train Smarter ")
                        .border_style(Style::default().fg(accent_blue)),
                )
                .alignment(Alignment::Center),
            popup,
        );
    }
}

/// Footer rendering function
fn footer(current: Screen, app: &App) -> Paragraph<'_> {
    let palette = app.settings.palette();
    let muted = palette.muted;
    let accent = palette.accent;
    let highlight = Style::default().fg(accent).add_modifier(Modifier::BOLD);
    let bold_hl = Style::default().add_modifier(Modifier::BOLD);
    let sep = Span::styled(" | ", highlight.fg(muted));

    // Initialize un-highlighted
    let mainspan = Span::styled(" Main page", bold_hl);
    let conspan = Span::styled(" Control panel", bold_hl);
    let dbspan = Span::styled(" Database", bold_hl);
    let setspan = Span::styled(" Settings", bold_hl);
    let devspan = Span::styled(" Devices", bold_hl);
    let statsspan = Span::styled(" Stats", bold_hl);
    let makespan = Span::styled(" Make Workout", bold_hl);
    let userspan = Span::styled(app.user(), highlight);

    let current_page: Span<'_> = match current {
        Screen::Main => mainspan,
        Screen::Control => conspan,
        Screen::Database => dbspan,
        Screen::Settings => setspan,
        Screen::Devices => devspan,
        Screen::Stats => statsspan,
        Screen::MakeWorkout => makespan,
        // A session drill-down is still "inside" the Database screen.
        Screen::SessionDetail => dbspan,
    };

    let footerspan = vec![current_page, sep.clone(), userspan, sep.clone()];
    let footerline = Line::from(footerspan);
    let footerblock = Block::default()
        .borders(Borders::LEFT | Borders::RIGHT | Borders::TOP)
        .fg(muted)
        .border_type(BorderType::Rounded);

    Paragraph::new(footerline).block(footerblock)
}

/// Draws the main (home) screen of the application.
fn main_draw(frame: &mut Frame, area: Rect, app: &App) {
    let livedata = &app.livedata;
    let userdata = app.userdata();
    let selected = app.selections().main();
    let (conn_name, conn_state) = app.connection();

    // --- Theme (Palette-driven) ---
    let palette = app.settings.palette();
    let accent_red = palette.red;
    let accent_blue = palette.accent;
    let dim = palette.muted;

    // --- Layout ---
    // [ status bar (full width) ]
    // [ pinned menu | BigText logo + info panel ]
    // [ keybind bar (full width) ]
    let [status_area, body_area, keys_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .areas(area);

    let [menu_area, content_area] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(24), Constraint::Min(20)])
        .areas(body_area);

    let [logo_area, info_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(9), Constraint::Min(1)])
        .areas(content_area);
    let [info_area, suggestion_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(6)])
        .areas(info_area);

    // --- Status bar ---
    let conn_style = match &conn_state {
        BleUiState::Connected => palette.green,
        BleUiState::Error(_) => palette.red,
        _ => palette.muted,
    };
    let workout_label = match app.workout() {
        Some(w) => {
            let name = w.name.clone().unwrap_or_else(|| "Workout".to_string());
            format!("{name} — {} min", w.total_seconds / 60)
        }
        None => "none".to_string(),
    };
    let ftp = userdata.ftp();
    let strava_label = if app.strava_connected {
        "Strava: connected".to_string()
    } else {
        "Strava: not linked".to_string()
    };
    let status_lines = vec![
        Line::from(vec![
            Span::styled(" Trainer:  ", Style::default().fg(dim)),
            Span::styled(conn_name.clone(), Style::default().fg(palette.text)),
            Span::styled(
                format!(" [{}]", conn_state.label()),
                Style::default().fg(conn_style).add_modifier(Modifier::BOLD),
            ),
            Span::styled("   |   Workout:  ", Style::default().fg(dim)),
            Span::styled(workout_label.clone(), Style::default().fg(palette.text)),
            Span::styled("   |   FTP ", Style::default().fg(dim)),
            Span::styled(
                ftp.to_string(),
                Style::default()
                    .fg(palette.magenta)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Strava:  ", Style::default().fg(dim)),
            Span::styled(
                strava_label,
                if app.strava_connected {
                    Style::default().fg(palette.green)
                } else {
                    Style::default().fg(dim)
                },
            ),
            if let Some(msg) = &app.strava_status {
                Span::styled(format!("  ({msg})"), Style::default().fg(dim))
            } else {
                Span::styled("", Style::default().fg(dim))
            },
            Span::styled("   |   ", Style::default().fg(dim)),
            Span::styled(
                format!("Last: {}W / {}bpm", livedata.crnt_pwr, livedata.crnt_hr),
                if livedata.crnt_pwr > 0 {
                    Style::default().fg(palette.text)
                } else {
                    Style::default().fg(dim)
                },
            ),
        ]),
    ];
    let status_block = Block::default()
        .title(" STATUS ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(accent_blue));
    frame.render_widget(
        Paragraph::new(status_lines).block(status_block),
        status_area,
    );

    // --- Left pinned menu ---
    let menu_items: Vec<(&str, MainSelection)> = vec![
        ("START NEW RIDE", MainSelection::NewRide),
        ("CONTROL PANEL", MainSelection::Control),
        ("WORKOUTS", MainSelection::Workouts),
        ("MAKE WORKOUT", MainSelection::MakeWorkout),
        ("SETTINGS", MainSelection::Settings),
        ("DEVICES", MainSelection::Devices),
        ("STATS", MainSelection::Stats),
        ("QUIT", MainSelection::Quit),
    ];

    let mut menu_lines: Vec<Line> = Vec::new();
    for (label, sel) in &menu_items {
        let is_selected = *sel == *selected;
        let style = if is_selected {
            Style::default()
                .fg(palette.text)
                .bg(palette.secondary)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(dim)
        };
        menu_lines.push(Line::from(Span::styled(format!("  {label}  "), style)));
    }

    // New-rider onboarding hint below the menu items.
    if !app.has_ride_history && !matches!(app.ble, BleUiState::Connected) {
        menu_lines.push(Line::from(""));
        menu_lines.push(Line::from(Span::styled(
            "NEW RIDER?  Ramp Test:",
            Style::default().fg(dim),
        )));
        menu_lines.push(Line::from(Span::styled(
            "Database → Workouts → Ramp Test",
            Style::default().fg(accent_blue),
        )));
    }

    let menu_block = Block::default()
        .title(" MENU ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(accent_blue));
    frame.render_widget(Paragraph::new(menu_lines), menu_block.inner(menu_area));
    frame.render_widget(menu_block, menu_area);

    // --- Right content: BigText logo + info panel ---
    let logo = BigText::builder()
        .pixel_size(PixelSize::Full)
        .style(Style::default().fg(accent_red))
        .lines(vec![Line::from("OLYMPUS")])
        .alignment(Alignment::Center)
        .build();
    frame.render_widget(logo, logo_area);

    let info_lines = vec![
        Line::from(Span::styled(
            "Free open-source turbo trainer — by Draconis",
            Style::default().fg(accent_blue),
        ))
        .alignment(Alignment::Center),
        Line::from(""),
        Line::from(vec![
            Span::styled("Workout:  ", Style::default().fg(dim)),
            Span::styled(workout_label.clone(), Style::default().fg(palette.text)),
        ])
        .alignment(Alignment::Center),
        Line::from(vec![
            Span::styled("FTP:      ", Style::default().fg(dim)),
            Span::styled(
                ftp.to_string(),
                Style::default()
                    .fg(palette.magenta)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" W", Style::default().fg(dim)),
        ])
        .alignment(Alignment::Center),
        Line::from(vec![
            Span::styled("Last:     ", Style::default().fg(dim)),
            Span::styled(
                format!("{}W / {}bpm", livedata.crnt_pwr, livedata.crnt_hr),
                if livedata.crnt_pwr > 0 {
                    Style::default().fg(palette.text)
                } else {
                    Style::default().fg(dim)
                },
            ),
        ])
        .alignment(Alignment::Center),
    ];
    let mut info_lines = info_lines;
    if !app.recent_sessions.is_empty() {
        info_lines.push(Line::from(""));
        info_lines.push(
            Line::from(Span::styled(
                "Recent rides",
                Style::default()
                    .fg(accent_blue)
                    .add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Center),
        );
        for s in app.recent_sessions.iter().take(3) {
            let when: String = s.recorded_at.chars().take(16).collect();
            info_lines.push(
                Line::from(vec![
                    Span::styled(format!("{when}  "), Style::default().fg(dim)),
                    Span::styled(
                        format!("{:.1} km  ", s.total_distance),
                        Style::default().fg(palette.text),
                    ),
                    Span::styled(
                        format!("{} W avg", s.avg_power),
                        Style::default().fg(palette.magenta),
                    ),
                ])
                .alignment(Alignment::Center),
            );
        }
    }
    frame.render_widget(Paragraph::new(info_lines), info_area);

    // --- Suggested workout card (placeholder pick) ---
    let suggestion_lines = match app.suggested_workout() {
        Some(w) => {
            let mm = w.duration_seconds / 60;
            let ss = w.duration_seconds % 60;
            vec![
                Line::from(Span::styled(
                    w.name.clone(),
                    Style::default()
                        .fg(palette.text)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(vec![
                    Span::styled(format!("{mm:02}:{ss:02}"), Style::default().fg(dim)),
                    Span::styled("   TSS ", Style::default().fg(dim)),
                    Span::styled(
                        format!("{:.0}", w.tss),
                        Style::default().fg(palette.magenta),
                    ),
                ]),
                Line::from(Span::styled(
                    "[g] start  -  placeholder pick (closest to 45 min)",
                    Style::default().fg(accent_blue),
                )),
            ]
        }
        None => vec![
            Line::from(Span::styled(
                "No workouts found",
                Style::default()
                    .fg(palette.text)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "Drop a .zwo / .erg file in data/workouts/",
                Style::default().fg(dim),
            )),
        ],
    };
    frame.render_widget(
        Paragraph::new(suggestion_lines).block(
            Block::default()
                .title(" Suggested today ")
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(accent_blue)),
        ),
        suggestion_area,
    );

    // --- Keybind bar ---
    let keybinds = Line::from(vec![
        Span::styled("↑/↓  pick   ", Style::default().fg(dim)),
        Span::styled(
            "Enter",
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  start   ", Style::default().fg(dim)),
        Span::styled(
            "d",
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  workouts   ", Style::default().fg(dim)),
        Span::styled(
            "w",
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  builder   ", Style::default().fg(dim)),
        Span::styled(
            "s",
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  settings   ", Style::default().fg(dim)),
    ])
    .alignment(Alignment::Center);
    frame.render_widget(keybinds, keys_area);
}

/// Idle "ready" panel for the Control screen: shown whenever no ride is in
/// progress. Surfaces the real trainer connection state and loaded workout and
/// tells the rider how to start, instead of painting a live dashboard out of
/// zeros.
fn idle_control_draw(frame: &mut Frame, area: Rect, app: &App) {
    let palette = app.settings.palette();
    let accent = palette.accent;
    let muted = palette.muted;
    let text = palette.text;
    let subtext = palette.subtext;
    let green = palette.green;
    let red = palette.red;

    let (conn_name, conn_state) = app.connection();
    let conn_style = match &conn_state {
        BleUiState::Connected => green,
        BleUiState::Error(_) => red,
        _ => muted,
    };

    let workout_note = match app.workout() {
        Some(w) => {
            let name = w.name.clone().unwrap_or_else(|| "Workout".to_string());
            format!("{name} — {} min", w.total_seconds / 60)
        }
        None => "none loaded — pick one in Database → Workouts".to_string(),
    };

    let block = Block::default()
        .title(" CONTROL PANEL ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(accent));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  READY — NO RIDE IN PROGRESS  ",
            Style::default().fg(text).add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Center),
        Line::from(""),
        Line::from(vec![
            Span::styled("Trainer:  ", Style::default().fg(muted)),
            Span::styled(conn_name, Style::default().fg(text)),
            Span::styled(
                format!("  [{}]", conn_state.label()),
                Style::default().fg(conn_style).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Strap:    ", Style::default().fg(muted)),
            if app.strap_connected() {
                Span::styled(app.strap_name.clone(), Style::default().fg(text))
            } else {
                Span::styled(
                    "none — HR from the trainer (if it reports one)",
                    Style::default().fg(subtext),
                )
            },
        ]),
        Line::from(vec![
            Span::styled("Workout:  ", Style::default().fg(muted)),
            Span::styled(workout_note, Style::default().fg(subtext)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Start a ride:  Enter / Space   ·   Pick a workout:  Database (d)",
            Style::default().fg(subtext),
        )),
        Line::from(Span::styled(
            "Pair a trainer:  Settings (s) → Bluetooth → Enter to scan",
            Style::default().fg(subtext),
        )),
        Line::from(Span::styled(
            "Back:  m   ·   Keybinds:  ?",
            Style::default().fg(muted),
        ))
        .alignment(Alignment::Center),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Draws the Control screen, showing the live dashboard or idle status.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MetricTile {
    Power,
    Hr,
    Speed,
}

fn control_tile_order(layout: crate::data::ControlLayout) -> [MetricTile; 3] {
    match layout {
        crate::data::ControlLayout::PowerFocus => {
            [MetricTile::Power, MetricTile::Hr, MetricTile::Speed]
        }
        crate::data::ControlLayout::HrFocus => {
            [MetricTile::Hr, MetricTile::Power, MetricTile::Speed]
        }
        crate::data::ControlLayout::Balanced => {
            [MetricTile::Power, MetricTile::Speed, MetricTile::Hr]
        }
    }
}

fn draw_power_tile(frame: &mut Frame, rect: Rect, app: &App, big: bool) {
    let livedata = &app.livedata;
    let userdata = app.userdata();
    let palette = app.settings.palette();
    let pwr_zone = coggan_pwr_model(livedata.crnt_pwr, userdata.profile.ftp);
    let pwr_color = zone2color(pwr_zone);
    let pwrblock = Block::default()
        .title(" POWER ")
        .borders(Borders::ALL)
        .fg(pwr_color)
        .border_type(BorderType::Rounded);
    let inner = pwrblock.inner(rect);
    frame.render_widget(pwrblock, rect);
    if big {
        let [header, main, graph, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("ZONE "),
                Span::styled(
                    format!("{}", pwr_zone),
                    Style::default().fg(pwr_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  /  ", Style::default().fg(palette.muted)),
                Span::styled(
                    format!("FTP {}W", userdata.profile.ftp),
                    Style::default().fg(palette.muted),
                ),
            ])),
            header,
        );
        let pwr_pixel = if main.height >= 6 {
            PixelSize::Full
        } else {
            PixelSize::Quadrant
        };
        let pwr_big = BigText::builder()
            .pixel_size(pwr_pixel)
            .style(Style::default().fg(pwr_color))
            .lines(vec![format!("{}", livedata.crnt_pwr).into()])
            .build();
        frame.render_widget(pwr_big, main);
        let pwr_hist: Vec<f64> = app
            .power_history()
            .iter()
            .copied()
            .map(|x| x as f64)
            .collect();
        let pwr_hist_max = pwr_hist.iter().copied().fold(0.0, f64::max);
        let pwr_max = (pwr_hist_max).max(userdata.profile.ftp as f64).max(10.0) * 1.1;
        let pwr_points = tail_points(&pwr_hist, graph.width as usize, |v| v);
        frame.render_widget(line_chart(&pwr_points, pwr_color, &palette, pwr_max), graph);
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("TARGET ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{}W", livedata.target_pwr),
                        Style::default()
                            .fg(palette.yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("   MODE ", Style::default().fg(palette.muted)),
                    Span::styled(
                        if app.erg_override.is_some() {
                            "HOLD"
                        } else {
                            "AUTO"
                        },
                        Style::default()
                            .fg(if app.erg_override.is_some() {
                                palette.yellow
                            } else {
                                palette.green
                            })
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("AVG ", Style::default().fg(palette.muted)),
                    Span::raw(format!("{}W", livedata.avg_pwr)),
                    Span::styled("  MAX ", Style::default().fg(palette.muted)),
                    Span::raw(format!("{}W", livedata.max_pwr)),
                    Span::styled("  NP ", Style::default().fg(palette.muted)),
                    Span::raw(format!("{}W", livedata.normalized_pwr as u32)),
                ]),
            ]),
            footer,
        );
    } else {
        let [value, graph, footer] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(2),
            Constraint::Length(1),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{}", livedata.crnt_pwr),
                    Style::default().fg(pwr_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" W", Style::default().fg(palette.muted)),
                Span::styled(format!("  Z{}", pwr_zone), Style::default().fg(pwr_color)),
            ]))
            .alignment(Alignment::Center),
            value,
        );
        let pwr_hist: Vec<f64> = app
            .power_history()
            .iter()
            .copied()
            .map(|x| x as f64)
            .collect();
        let pwr_hist_max = pwr_hist.iter().copied().fold(0.0, f64::max);
        let pwr_max = (pwr_hist_max).max(userdata.profile.ftp as f64).max(10.0) * 1.1;
        let pwr_points = tail_points(&pwr_hist, graph.width as usize, |v| v);
        frame.render_widget(line_chart(&pwr_points, pwr_color, &palette, pwr_max), graph);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("AVG ", Style::default().fg(palette.muted)),
                Span::raw(format!("{}W", livedata.avg_pwr)),
                Span::styled("  MAX ", Style::default().fg(palette.muted)),
                Span::raw(format!("{}W", livedata.max_pwr)),
            ]))
            .alignment(Alignment::Center),
            footer,
        );
    }
}

fn draw_hr_tile(frame: &mut Frame, rect: Rect, app: &App, big: bool) {
    let livedata = &app.livedata;
    let userdata = app.userdata();
    let palette = app.settings.palette();
    let hr_zone = crate::math::olt_hr_model(livedata.crnt_hr, userdata.profile.max_hr);
    let hr_color = zone2color(hr_zone);
    let hrblock = Block::default()
        .title(" HEART RATE ")
        .borders(Borders::ALL)
        .fg(hr_color)
        .border_type(BorderType::Rounded);
    let inner = hrblock.inner(rect);
    frame.render_widget(hrblock, rect);
    if big {
        let [header, main, graph, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("ZONE "),
                Span::styled(
                    format!("{}", hr_zone),
                    Style::default().fg(hr_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  /  ", Style::default().fg(palette.muted)),
                Span::styled(
                    format!("MAX {} BPM", userdata.profile.max_hr),
                    Style::default().fg(palette.muted),
                ),
            ])),
            header,
        );
        let px = if main.height >= 6 {
            PixelSize::Full
        } else {
            PixelSize::Quadrant
        };
        let bigtxt = BigText::builder()
            .pixel_size(px)
            .style(Style::default().fg(hr_color))
            .lines(vec![format!("{}", livedata.crnt_hr).into()])
            .build();
        frame.render_widget(bigtxt, main);
        let hist: Vec<f64> = app.hr_history().map(|x| x as f64).collect();
        let maxv = hist
            .iter()
            .copied()
            .fold(0.0, f64::max)
            .max(userdata.profile.max_hr as f64)
            .max(10.0)
            * 1.1;
        let pts = tail_points(&hist, graph.width as usize, |v| v);
        frame.render_widget(line_chart(&pts, hr_color, &palette, maxv), graph);
        frame.render_widget(
            Paragraph::new(vec![Line::from(vec![
                Span::styled("AVG ", Style::default().fg(palette.muted)),
                Span::raw(format!("{} BPM", livedata.avg_hr)),
                Span::styled("  MAX ", Style::default().fg(palette.muted)),
                Span::raw(format!("{} BPM", livedata.max_hr)),
            ])]),
            footer,
        );
    } else {
        let [value, graph, footer] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(2),
            Constraint::Length(1),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{}", livedata.crnt_hr),
                    Style::default().fg(hr_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" BPM", Style::default().fg(palette.muted)),
                Span::styled(format!("  Z{}", hr_zone), Style::default().fg(hr_color)),
            ]))
            .alignment(Alignment::Center),
            value,
        );
        let hist: Vec<f64> = app.hr_history().map(|x| x as f64).collect();
        let maxv = hist
            .iter()
            .copied()
            .fold(0.0, f64::max)
            .max(userdata.profile.max_hr as f64)
            .max(10.0)
            * 1.1;
        let pts = tail_points(&hist, graph.width as usize, |v| v);
        frame.render_widget(line_chart(&pts, hr_color, &palette, maxv), graph);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("AVG ", Style::default().fg(palette.muted)),
                Span::raw(format!("{}", livedata.avg_hr)),
                Span::styled("  MAX ", Style::default().fg(palette.muted)),
                Span::raw(format!("{}", livedata.max_hr)),
            ]))
            .alignment(Alignment::Center),
            footer,
        );
    }
}

fn draw_speed_tile(frame: &mut Frame, rect: Rect, app: &App, big: bool) {
    let livedata = &app.livedata;
    let palette = app.settings.palette();
    let block = Block::default()
        .title(" SPEED ")
        .borders(Borders::ALL)
        .fg(palette.green)
        .border_type(BorderType::Rounded);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if big {
        let [header, main, graph, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(
                "KM/H",
                Style::default().fg(palette.muted),
            )])),
            header,
        );
        let px = if main.height >= 6 {
            PixelSize::Full
        } else {
            PixelSize::Quadrant
        };
        let bigtxt = BigText::builder()
            .pixel_size(px)
            .style(Style::default().fg(palette.green))
            .lines(vec![format!("{:.1}", livedata.crnt_vel).into()])
            .build();
        frame.render_widget(bigtxt, main);
        let hist: Vec<f64> = app
            .vel_history()
            .iter()
            .copied()
            .map(|x| x as f64)
            .collect();
        let maxv = hist.iter().copied().fold(0.0, f64::max).max(1.0) * 1.1;
        let pts = tail_points(&hist, graph.width as usize, |v| v);
        frame.render_widget(line_chart(&pts, palette.green, &palette, maxv), graph);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("AVG ", Style::default().fg(palette.muted)),
                Span::raw(format!("{:.1}", livedata.avg_vel)),
                Span::styled("  MAX ", Style::default().fg(palette.muted)),
                Span::raw(format!("{:.1}", livedata.max_vel)),
            ])),
            footer,
        );
    } else {
        let [value, graph, footer] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(2),
            Constraint::Length(1),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("{:.1}", livedata.crnt_vel),
                    Style::default()
                        .fg(palette.green)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" KM/H", Style::default().fg(palette.muted)),
            ]))
            .alignment(Alignment::Center),
            value,
        );
        let hist: Vec<f64> = app
            .vel_history()
            .iter()
            .copied()
            .map(|x| x as f64)
            .collect();
        let maxv = hist.iter().copied().fold(0.0, f64::max).max(1.0) * 1.1;
        let pts = tail_points(&hist, graph.width as usize, |v| v);
        frame.render_widget(line_chart(&pts, palette.green, &palette, maxv), graph);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("AVG ", Style::default().fg(palette.muted)),
                Span::raw(format!("{:.1}", livedata.avg_vel)),
                Span::styled("  MAX ", Style::default().fg(palette.muted)),
                Span::raw(format!("{:.1}", livedata.max_vel)),
            ]))
            .alignment(Alignment::Center),
            footer,
        );
    }
}

fn draw_metric_tile(frame: &mut Frame, rect: Rect, app: &App, tile: MetricTile, big: bool) {
    match tile {
        MetricTile::Power => draw_power_tile(frame, rect, app, big),
        MetricTile::Hr => draw_hr_tile(frame, rect, app, big),
        MetricTile::Speed => draw_speed_tile(frame, rect, app, big),
    }
}

fn active_control_draw(frame: &mut Frame, area: Rect, app: &App) {
    // No ride in progress: show a real status panel instead of a zeroed-out
    // live dashboard (no made-up numbers — data only ever comes from trainers).
    if !app.in_ride() {
        idle_control_draw(frame, area, app);
        return;
    }

    let livedata = &app.livedata;
    let userdata = app.userdata();

    // --- Theme (Palette-driven) ---
    let palette = app.settings.palette();

    // ============================================================
    // MAIN LAYOUT
    // ============================================================

    let [metrics, stats] =
        Layout::vertical([Constraint::Percentage(68), Constraint::Percentage(32)]).areas(area);

    // Big power panel + HR/cadence/speed
    let [pwrrect, right_metrics] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(metrics);

    let [hrrect, bottom_metrics] =
        Layout::vertical([Constraint::Percentage(55), Constraint::Percentage(45)])
            .areas(right_metrics);

    let [rpmrect, velrect] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .areas(bottom_metrics);

    // Bottom information row
    let [pwrzrect, statrect, intvlrect, sysrect] = Layout::horizontal([
        Constraint::Percentage(40),
        Constraint::Percentage(20),
        Constraint::Percentage(20),
        Constraint::Percentage(20),
    ])
    .areas(stats);

    let tiles = control_tile_order(app.settings.control_layout);
    let metric_rect = |t: MetricTile| -> Rect {
        if t == tiles[0] {
            pwrrect
        } else if t == tiles[1] {
            hrrect
        } else {
            velrect
        }
    };
    draw_metric_tile(frame, metric_rect(tiles[0]), app, tiles[0], true);
    draw_metric_tile(frame, metric_rect(tiles[1]), app, tiles[1], false);
    draw_metric_tile(frame, metric_rect(tiles[2]), app, tiles[2], false);

    // ============================================================
    // CADENCE
    // ============================================================

    let rpmblock = Block::default()
        .title(" CADENCE ")
        .borders(Borders::ALL)
        .fg(palette.blue)
        .border_type(BorderType::Rounded);

    let rpminner = rpmblock.inner(rpmrect);
    frame.render_widget(rpmblock, rpmrect);

    let [rpm_value, rpm_graph, rpm_footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .areas(rpminner);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{}", livedata.crnt_rpm),
                Style::default()
                    .fg(palette.blue)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" RPM", Style::default().fg(palette.muted)),
        ]))
        .alignment(Alignment::Center),
        rpm_value,
    );

    let rpm_hist: Vec<f64> = app.rpm_history().map(|x| x as f64).collect();
    let rpm_hist_max = rpm_hist.iter().copied().fold(0.0, f64::max);
    let rpm_max = rpm_hist_max.max(1.0) * 1.1;
    let rpm_points = tail_points(&rpm_hist, rpm_graph.width as usize, |v| v);
    frame.render_widget(
        line_chart(&rpm_points, palette.blue, &palette, rpm_max),
        rpm_graph,
    );

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("MAX ", Style::default().fg(palette.muted)),
            Span::raw(format!("{}", livedata.max_rpm)),
            Span::raw("    "),
            Span::styled("AVG ", Style::default().fg(palette.muted)),
            Span::raw(format!("{}", livedata.avg_rpm)),
            Span::raw("    "),
            Span::styled("TRGT ", Style::default().fg(palette.muted)),
            Span::raw(format!("{}", livedata.target_rpm)),
        ]))
        .alignment(Alignment::Center),
        rpm_footer,
    );

    // ============================================================
    // SPEED
    // ============================================================

    let velblock = Block::default()
        .title(" SPEED ")
        .borders(Borders::ALL)
        .fg(palette.green)
        .border_type(BorderType::Rounded);

    let velinner = velblock.inner(velrect);
    frame.render_widget(velblock, velrect);

    let [vel_value, vel_graph, vel_footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .areas(velinner);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{:.1}", livedata.crnt_vel),
                Style::default()
                    .fg(palette.green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" KM/H", Style::default().fg(palette.muted)),
        ]))
        .alignment(Alignment::Center),
        vel_value,
    );

    let vel_hist: Vec<f64> = app
        .vel_history()
        .iter()
        .copied()
        .map(|x| x as f64)
        .collect();
    let vel_hist_max = vel_hist.iter().copied().fold(0.0, f64::max);
    let vel_max = vel_hist_max.max(1.0) * 1.1;
    let vel_points = tail_points(&vel_hist, vel_graph.width as usize, |v| v);
    frame.render_widget(
        line_chart(&vel_points, palette.green, &palette, vel_max),
        vel_graph,
    );

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("AVG ", Style::default().fg(palette.muted)),
            Span::raw(format!("{:.1}", livedata.avg_vel)),
            Span::styled("  MAX ", Style::default().fg(palette.muted)),
            Span::raw(format!("{:.1}", livedata.max_vel)),
        ]))
        .alignment(Alignment::Center),
        vel_footer,
    );

    // ============================================================
    // POWER ZONES
    // ============================================================

    let pwrzblock = Block::default()
        .title(" POWER ZONES ")
        .borders(Borders::ALL)
        .fg(palette.muted)
        .border_type(BorderType::Rounded);

    let pwrzinner = pwrzblock.inner(pwrzrect);
    frame.render_widget(pwrzblock, pwrzrect);

    let zone_layout: [Rect; 7] = Layout::vertical(vec![Constraint::Length(1); 7]).areas(pwrzinner);

    // Distribution of ride time spent in each Coggan zone, shown as a bar
    // scaled to the zone where the rider spent the most time.
    let max_zone = livedata
        .zone_seconds
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(1);
    let live_zone = coggan_pwr_model(livedata.crnt_pwr, userdata.profile.ftp);

    for (i, rect) in zone_layout.iter().enumerate() {
        let z = (i + 1) as u16;
        let secs = livedata.zone_seconds[i];
        let ratio = secs as f64 / max_zone as f64;
        let is_current = live_zone == z;

        let style = if is_current {
            Style::default()
                .fg(zone2color(z))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(zone2color(z))
        };

        let prefix = if is_current { "▶" } else { " " };
        let label = format!("{prefix}Z{z} {:>2}:{:02}", secs / 60, secs % 60);

        frame.render_widget(
            Gauge::default()
                .ratio(ratio.clamp(0.0, 1.0))
                .label(label)
                .use_unicode(true)
                .gauge_style(style),
            *rect,
        );
    }

    // ============================================================
    // RIDE STATS
    // ============================================================

    let statblock = Block::default()
        .title(" RIDE STATS ")
        .borders(Borders::ALL)
        .fg(palette.muted)
        .border_type(BorderType::Rounded);

    let statinner = statblock.inner(statrect);
    frame.render_widget(statblock, statrect);

    let hours = livedata.elapsed_secs / 3600;
    let minutes = (livedata.elapsed_secs / 60) % 60;
    let seconds = livedata.elapsed_secs % 60;

    let elev = if livedata.alti > 0.0 {
        format!("{:.0} m", livedata.alti)
    } else {
        "-- (ERG mode)".to_string()
    };
    let grad = if livedata.grad.abs() > 0.05 {
        format!("{:.1} %", livedata.grad)
    } else {
        "-- (ERG mode)".to_string()
    };

    let stattext = Paragraph::new(vec![
        Line::from(format!(
            "TIME       {:02}:{:02}:{:02}",
            hours, minutes, seconds
        )),
        Line::from(format!("DIST       {:.1} km", livedata.elapsed_distance)),
        Line::from(format!("ELEV       {elev}")),
        Line::from(format!("GRAD       {grad}")),
        Line::from(format!("CAL        {} kcal", livedata.calories)),
        Line::from(format!("TSS        {}", livedata.tss)),
        Line::from(format!("IF         {:.2}", livedata.ifac)),
    ]);

    frame.render_widget(stattext, statinner);

    // ============================================================
    // INTERVALS
    // ============================================================

    let intvlblock = Block::default()
        .title(" INTERVALS ")
        .borders(Borders::ALL)
        .fg(palette.muted)
        .border_type(BorderType::Rounded);

    let intvlinner = intvlblock.inner(intvlrect);
    frame.render_widget(intvlblock, intvlrect);

    let elapsed = livedata.elapsed_secs;
    let interval_lines: Vec<Line> = match app.workout() {
        Some(w) => {
            let name = w.name.clone().unwrap_or_else(|| "Workout".to_string());
            let total = w.total_seconds;
            let total_remain = total.saturating_sub(elapsed);
            match w.step_at(elapsed) {
                Some(step) => {
                    let step_idx = w
                        .steps
                        .iter()
                        .position(|s| {
                            s.start_secs == step.start_secs && s.target_power == step.target_power
                        })
                        .unwrap_or(0);
                    let step_no = step_idx + 1;
                    let step_total = w.steps.len();
                    let done = (elapsed.saturating_sub(step.start_secs)) as i64;
                    let remain = (step.end_secs.saturating_sub(elapsed)) as i64;
                    let next = w.steps.get(step_idx + 1);
                    let next_line = match next {
                        Some(ns) => {
                            let dur = ns.end_secs.saturating_sub(ns.start_secs);
                            Line::from(vec![
                                Span::styled("NEXT ", palette.muted),
                                Span::styled(
                                    format!("{}W", ns.target_power),
                                    Style::default().fg(palette.text),
                                ),
                                Span::styled(
                                    format!("  {:02}:{:02}", dur / 60, dur % 60),
                                    palette.muted,
                                ),
                            ])
                        }
                        None => Line::from(Span::styled("NEXT  finish", palette.muted)),
                    };
                    let mode = if app.erg_override.is_some() {
                        "HOLD"
                    } else {
                        "AUTO"
                    };
                    vec![
                        Line::from(Span::styled(
                            format!("{name}  {step_no}/{step_total}"),
                            Style::default()
                                .fg(palette.accent)
                                .add_modifier(Modifier::BOLD),
                        )),
                        Line::from(vec![
                            Span::styled("TARGET ", palette.muted),
                            Span::styled(
                                format!("{}W", step.target_power),
                                Style::default()
                                    .fg(palette.yellow)
                                    .add_modifier(Modifier::BOLD),
                            ),
                            Span::styled("  ", palette.muted),
                            Span::styled(
                                mode,
                                Style::default()
                                    .fg(if app.erg_override.is_some() {
                                        palette.yellow
                                    } else {
                                        palette.green
                                    })
                                    .add_modifier(Modifier::BOLD),
                            ),
                        ]),
                        Line::from(vec![
                            Span::styled(
                                format!("in {:02}:{:02}", done / 60, done % 60),
                                palette.green,
                            ),
                            Span::raw("  "),
                            Span::styled(
                                format!("rem {:02}:{:02}", remain / 60, remain % 60),
                                palette.red,
                            ),
                        ]),
                        next_line,
                        Line::from(Span::styled(
                            format!(
                                "workout left {:02}:{:02}",
                                total_remain / 60,
                                total_remain % 60
                            ),
                            palette.muted,
                        )),
                    ]
                }
                None => {
                    let state = if w.is_finished(elapsed) {
                        "COMPLETE"
                    } else {
                        "PAUSED"
                    };
                    vec![
                        Line::from(Span::styled(
                            format!("{name}  {state}"),
                            Style::default()
                                .fg(palette.yellow)
                                .add_modifier(Modifier::BOLD),
                        )),
                        Line::from(""),
                        Line::from(Span::styled(
                            format!(
                                "elapsed {:02}:{:02}:{:02} / total {:02}:{:02}",
                                elapsed / 3600,
                                (elapsed / 60) % 60,
                                elapsed % 60,
                                total / 60,
                                total % 60
                            ),
                            palette.muted,
                        )),
                    ]
                }
            }
        }
        None => vec![
            Line::from(Span::styled(
                "FREE RIDE",
                Style::default()
                    .fg(palette.green)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled("ERG off - ride freely", palette.muted)),
            Line::from(Span::styled(
                format!("Nudge step: {}W (+/-)", app.settings.erg_step_w),
                palette.muted,
            )),
        ],
    };

    frame.render_widget(
        Paragraph::new(interval_lines).alignment(Alignment::Center),
        intvlinner,
    );

    // ============================================================
    // SYSTEM
    // ============================================================

    let sysblock = Block::default()
        .title(" SYSTEM ")
        .borders(Borders::ALL)
        .fg(palette.muted)
        .border_type(BorderType::Rounded);

    let sysinner = sysblock.inner(sysrect);
    frame.render_widget(sysblock, sysrect);

    let uptime_h = livedata.elapsed_secs / 3600;
    let uptime_m = (livedata.elapsed_secs / 60) % 60;
    let uptime_s = livedata.elapsed_secs % 60;
    let uptime_str = if uptime_h > 0 {
        format!("{uptime_h:02}:{uptime_m:02}:{uptime_s:02}")
    } else {
        format!("{uptime_m:02}:{uptime_s:02}")
    };

    // Real trainer connection status (name + state, color-coded).
    let (conn_name, conn_state) = app.connection();
    let conn_style = match &conn_state {
        BleUiState::Connected => palette.green,
        BleUiState::Error(_) => palette.red,
        _ => palette.muted,
    };

    let systext = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("BT        ", Style::default().fg(palette.muted)),
            Span::styled(conn_name.to_string(), Style::default().fg(palette.text)),
            Span::styled(
                format!("  [{}]", conn_state.label()),
                Style::default().fg(conn_style).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("STRAP     ", Style::default().fg(palette.muted)),
            if app.strap_connected() {
                Span::styled(app.strap_name.clone(), Style::default().fg(palette.green))
            } else {
                Span::styled("none", Style::default().fg(palette.muted))
            },
        ]),
        Line::from(vec![
            Span::styled("UPTIME    ", Style::default().fg(palette.muted)),
            Span::raw(uptime_str),
        ]),
        Line::from(vec![
            Span::styled("VERSION   ", Style::default().fg(palette.muted)),
            Span::raw(app.version().to_string()),
        ]),
        Line::from(vec![
            Span::styled("FTP       ", Style::default().fg(palette.muted)),
            Span::raw(format!("{} W", userdata.profile.ftp)),
        ]),
        Line::from(vec![
            Span::styled("MAX HR    ", Style::default().fg(palette.muted)),
            Span::raw(format!("{} BPM", userdata.profile.max_hr)),
        ]),
        Line::from(vec![
            Span::styled("POWER     ", Style::default().fg(palette.muted)),
            Span::styled(
                format!("{} W", livedata.crnt_pwr),
                Style::default().fg(palette.yellow),
            ),
        ]),
        Line::from(vec![
            Span::styled("HR        ", Style::default().fg(palette.muted)),
            Span::styled(
                format!("{} BPM", livedata.crnt_hr),
                Style::default().fg(palette.red),
            ),
        ]),
    ]);

    frame.render_widget(systext, sysinner);

    // Ride-control hint strip at the bottom of the control panel.
    let [_, _, hint_area] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let hint_line = Line::from(vec![
        Span::styled("[+/-]", Style::default().fg(palette.yellow)),
        Span::styled("W  ", Style::default().fg(palette.muted)),
        Span::styled("[n/p]", Style::default().fg(palette.yellow)),
        Span::styled("step  ", Style::default().fg(palette.muted)),
        Span::styled("[e]", Style::default().fg(palette.yellow)),
        Span::styled("ERG  ", Style::default().fg(palette.muted)),
        Span::styled("[Space]", Style::default().fg(palette.yellow)),
        Span::styled("pause  ", Style::default().fg(palette.muted)),
        Span::styled("[Q]", Style::default().fg(palette.red)),
        Span::styled("finish", Style::default().fg(palette.muted)),
    ]);
    frame.render_widget(
        Paragraph::new(hint_line).alignment(Alignment::Center),
        hint_area,
    );

    // Footer error banner: surfaces BLE/ERG failures on the control panel so
    // a lost trainer is never silently ignored mid-ride.
    if let (_, BleUiState::Error(e)) = app.connection() {
        let [_, _, _, banner_area] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        let banner = Line::from(Span::styled(
            format!("⚠ {e}"),
            Style::default()
                .fg(palette.red)
                .add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Center);
        frame.render_widget(
            Paragraph::new(banner).bg(palette.red).fg(palette.text),
            banner_area,
        );
    }

    // Paused banner — centered over the control panel when ride is paused.
    if app.ride == RideState::Paused {
        let banner_area = centered_rect(42, 14, area);
        frame.render_widget(Clear, banner_area);
        let banner = Paragraph::new(vec![
            Line::from(Span::styled(
                "  PAUSED  ",
                Style::default()
                    .fg(palette.yellow)
                    .add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Center),
            Line::from(Span::styled(
                "Space: resume  •  Q: finish ride",
                Style::default().fg(palette.muted),
            ))
            .alignment(Alignment::Center),
        ])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(palette.yellow)),
        )
        .alignment(Alignment::Center);
        frame.render_widget(banner, banner_area);
    }
}

/// Draws the Database screen, showing the list of workouts or sessions.
/// Draws the Make Workout builder: an editable interval table beside a live
/// zone-coloured profile preview (colours follow the rider's FTP).
fn make_workout_draw(frame: &mut Frame, area: Rect, app: &App) {
    let palette = app.settings.palette();
    let ftp = app.userdata().profile.ftp;
    let builder = app.make_workout();

    let block = Block::default()
        .title(" Make Workout ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.accent));
    let inner = block.inner(area).inner(Margin {
        horizontal: 1,
        vertical: 0,
    });
    frame.render_widget(block, area);

    let [header_area, body_area, hint_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(5),
        Constraint::Length(2),
    ])
    .areas(inner);

    let total = builder.total_seconds();
    let name_line = if builder.editing_name {
        Line::from(vec![
            Span::styled("Name  ", Style::default().fg(palette.muted)),
            Span::styled(
                format!("{}_", builder.name_draft),
                Style::default()
                    .fg(palette.yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(vec![
            Span::styled("Name  ", Style::default().fg(palette.muted)),
            Span::styled(
                builder.name.clone(),
                Style::default()
                    .fg(palette.text)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("   [e] rename", Style::default().fg(palette.muted)),
        ])
    };
    let meta_line = Line::from(vec![
        Span::styled("Total ", Style::default().fg(palette.muted)),
        Span::styled(
            format!("{:02}:{:02}", total / 60, total % 60),
            Style::default().fg(palette.text),
        ),
        Span::styled("   Steps ", Style::default().fg(palette.muted)),
        Span::styled(
            format!("{}", builder.steps.len()),
            Style::default().fg(palette.text),
        ),
        Span::styled("   FTP ", Style::default().fg(palette.muted)),
        Span::styled(format!("{ftp}W"), Style::default().fg(palette.magenta)),
    ]);
    frame.render_widget(Paragraph::new(vec![name_line, meta_line]), header_area);

    let [table_area, preview_area] =
        Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)])
            .areas(body_area);

    // --- Step table ---
    let table_block = Block::default()
        .title(" Steps ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.muted));
    let table_inner = table_block.inner(table_area);
    frame.render_widget(table_block, table_area);

    let mut lines: Vec<Line> = vec![Line::from(Span::styled(
        "  #  Duration    Power   %FTP  Zone",
        Style::default()
            .fg(palette.accent)
            .add_modifier(Modifier::BOLD),
    ))];
    let visible = table_inner.height.saturating_sub(1) as usize;
    let offset = if visible == 0 {
        0
    } else {
        builder.selected.saturating_sub(visible - 1)
    };
    for (i, step) in builder
        .steps
        .iter()
        .enumerate()
        .skip(offset)
        .take(visible.max(1))
    {
        let zone = if ftp > 0 {
            coggan_pwr_model(step.target_power, ftp)
        } else {
            0
        };
        let pct = if ftp > 0 {
            (f32::from(step.target_power) / f32::from(ftp) * 100.0).round() as i64
        } else {
            0
        };
        let selected = i == builder.selected;
        let marker = if selected { ">" } else { " " };
        let style = if selected {
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(palette.subtext)
        };
        let zone_color = zone2color(zone);
        lines.push(Line::from(vec![
            Span::styled(
                format!(
                    "{marker} {:>2}  {:02}:{:02}   ",
                    i + 1,
                    step.duration_secs / 60,
                    step.duration_secs % 60
                ),
                style,
            ),
            Span::styled(
                format!("{:>4}W   ", step.target_power),
                Style::default().fg(zone_color),
            ),
            Span::styled(format!("{pct:>3}%   "), style),
            Span::styled(format!("Z{zone}"), Style::default().fg(zone_color)),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), table_inner);

    // --- Profile preview ---
    let preview_block = Block::default()
        .title(" Profile (FTP zones) ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.muted));
    let preview_inner = preview_block.inner(preview_area);
    frame.render_widget(preview_block, preview_area);

    let visible = preview_inner.height as usize;
    if visible > 0 {
        let max_power = builder
            .steps
            .iter()
            .map(|s| s.target_power)
            .max()
            .unwrap_or(1)
            .max(1);
        let offset = builder.selected.saturating_sub(visible - 1);
        let rows = Layout::vertical(vec![Constraint::Length(1); visible]).split(preview_inner);
        for (slot, (_, step)) in builder
            .steps
            .iter()
            .enumerate()
            .skip(offset)
            .take(visible)
            .enumerate()
        {
            let zone = if ftp > 0 {
                coggan_pwr_model(step.target_power, ftp)
            } else {
                0
            };
            let ratio =
                (f32::from(step.target_power) / f32::from(max_power)).clamp(0.0, 1.0) as f64;
            let label = format!(
                "{:02}:{:02} {:>4}W  Z{}",
                step.duration_secs / 60,
                step.duration_secs % 60,
                step.target_power,
                zone
            );
            frame.render_widget(
                Gauge::default()
                    .ratio(ratio)
                    .label(label)
                    .use_unicode(true)
                    .gauge_style(Style::default().fg(zone2color(zone))),
                rows[slot],
            );
        }
    }

    // --- Hints ---
    let hints = if builder.editing_name {
        vec![
            Line::from(Span::styled(
                "Type to rename  -  Enter commit  -  Esc cancel",
                Style::default().fg(palette.yellow),
            )),
            Line::from(Span::styled(
                "The name appears in the ride summary and saved files.",
                Style::default().fg(palette.muted),
            )),
        ]
    } else {
        vec![
            Line::from(Span::styled(
                "Up/Down row  -  Left/Right +/-30s  -  +/- power  -  a add  -  x delete  -  e rename",
                Style::default().fg(palette.subtext),
            )),
            Line::from(Span::styled(
                "Enter start ride  -  Esc back  -  save to data/workouts/ not wired yet",
                Style::default().fg(palette.muted),
            )),
        ]
    };
    frame.render_widget(Paragraph::new(hints), hint_area);
}

fn database_draw(frame: &mut Frame, area: Rect, app: &App) {
    let palette = app.settings.palette();

    let [sidebar_area, list_area] =
        Layout::horizontal([Constraint::Percentage(20), Constraint::Percentage(80)]).areas(area);

    // --- LEFT SIDEBAR: help + summary ---
    let tab_label = match app.database.tab {
        DatabaseTab::Workouts => "Workouts",
        DatabaseTab::Sessions => "Sessions",
    };
    let selected_index = app.database.selected;
    let total = match app.database.tab {
        DatabaseTab::Workouts => app.database.workouts.len(),
        DatabaseTab::Sessions => app.database.sessions.len(),
    };
    let sidebar_lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("Active: ", Style::default().fg(palette.muted)),
            Span::styled(tab_label, Style::default().fg(palette.accent)),
        ]),
        Line::from(format!(
            "Row {} / {}",
            if total > 0 { selected_index + 1 } else { 0 },
            total
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Keys",
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled("[Up/Down]", Style::default().fg(palette.yellow)),
            Span::styled(" move row", Style::default().fg(palette.muted)),
        ]),
        Line::from(vec![
            Span::styled("[Left/Right]", Style::default().fg(palette.yellow)),
            Span::styled(" switch list", Style::default().fg(palette.muted)),
        ]),
        Line::from(vec![
            Span::styled("[Enter]", Style::default().fg(palette.yellow)),
            Span::styled(" start workout", Style::default().fg(palette.muted)),
        ]),
        Line::from(vec![
            Span::styled("[d]", Style::default().fg(palette.yellow)),
            Span::styled(" main menu", Style::default().fg(palette.muted)),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(sidebar_lines).block(
            Block::new()
                .borders(Borders::ALL)
                .title(" Database ")
                .fg(palette.muted),
        ),
        sidebar_area,
    );

    // --- RIGHT: ACTIVE LIST ---
    let (title, rows): (&'static str, Vec<Line>) = match app.database.tab {
        // --- Saved Workouts ---
        DatabaseTab::Workouts => {
            let rows: Vec<Line> = app
                .database
                .workouts
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let is_sel = i == selected_index;
                    let name = std::path::Path::new(&w.path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&w.path)
                        .to_string();
                    let marker = if is_sel { " ▶ " } else { "   " };
                    let mm = w.duration_seconds / 60;
                    let ss = w.duration_seconds % 60;
                    let width = 40 - name.len();
                    let subtitle = format!(
                        "{:>width$} {:>6.0} TSS   {:2}:{:02}",
                        "",
                        w.tss,
                        mm,
                        ss,
                        width = width
                    );
                    Line::from(vec![
                        Span::styled(
                            marker,
                            if is_sel {
                                Style::default()
                                    .fg(palette.accent)
                                    .add_modifier(Modifier::BOLD)
                            } else {
                                Style::default().fg(palette.muted)
                            },
                        ),
                        Span::styled(
                            name.clone(),
                            if is_sel {
                                Style::default()
                                    .fg(palette.text)
                                    .add_modifier(Modifier::BOLD)
                            } else {
                                Style::default().fg(palette.muted)
                            },
                        ),
                        Span::styled("   ", Style::default().fg(palette.muted)),
                        Span::styled(
                            subtitle,
                            if is_sel {
                                Style::default().fg(palette.text)
                            } else {
                                Style::default().fg(palette.muted)
                            },
                        ),
                    ])
                })
                .collect();
            (" Workouts ", rows)
        }

        // --- Completed Sessions ---
        DatabaseTab::Sessions => {
            let header = Line::from(vec![Span::styled(
                "  Date                        Dist   AvgP   MaxP",
                Style::default()
                    .fg(palette.accent)
                    .add_modifier(Modifier::BOLD),
            )]);
            let mut rows = vec![header];
            for (i, s) in app.database.sessions.iter().enumerate() {
                let is_sel = i == selected_index;
                let line = Line::from(vec![
                    Span::styled(
                        if is_sel { "▶ " } else { "  " },
                        if is_sel {
                            Style::default()
                                .fg(palette.accent)
                                .add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(palette.muted)
                        },
                    ),
                    Span::styled(
                        format!(
                            "{:>24} {:>7.1} {:>6} {:>6}",
                            s.recorded_at, s.total_distance, s.avg_power, s.max_power
                        ),
                        if is_sel {
                            Style::default().fg(palette.text)
                        } else {
                            Style::default().fg(palette.muted)
                        },
                    ),
                ]);
                rows.push(line);
            }
            if rows.len() == 1 {
                rows.push(Line::from(Span::styled(
                    "  No sessions recorded yet.",
                    Style::default().fg(palette.muted),
                )));
            }
            (" Session History ", rows)
        }
    };

    frame.render_widget(
        Paragraph::new(rows).block(
            Block::new()
                .borders(Borders::ALL)
                .title(title)
                .fg(palette.text),
        ),
        list_area,
    );
}

/// Draws the Settings screen, allowing the user to configure application settings.
fn settings_draw(frame: &mut Frame, area: Rect, app: &App) {
    fn get_item_style(
        selected: &SettingsSelection,
        selection: SettingsSelection,
        sidebar_focused: bool,
        palette: &Palette,
    ) -> Style {
        if *selected == selection {
            if sidebar_focused {
                Style::default()
                    .fg(palette.base)
                    .bg(palette.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(palette.base)
                    .bg(palette.secondary)
                    .add_modifier(Modifier::BOLD)
            }
        } else {
            Style::default()
                .fg(palette.subtext)
                .add_modifier(Modifier::DIM)
        }
    }

    fn arrow(s: String, selected: bool) -> String {
        if selected {
            format!(" > {s}   ")
        } else {
            format!("   {s}   ")
        }
    }

    let palette = app.settings.palette();
    let selected = app.selections().settings();
    let focus = app.settings.focus;

    let [sidebar_area, controls_area] =
        Layout::horizontal([Constraint::Percentage(20), Constraint::Percentage(80)]).areas(area);

    let sidebar_focused = focus == Focus::Sidebar;
    let content_focused = focus == Focus::Content;
    let nav_title = " Settings ";
    let ctl_title = match selected {
        SettingsSelection::Appearance => " Appearance ",
        SettingsSelection::Preferences => " Preferences ",
        SettingsSelection::Parameters => " Parameters ",
        SettingsSelection::Bluetooth => " Bluetooth ",
        SettingsSelection::System => " System ",
        SettingsSelection::User => " User ",
        SettingsSelection::Strava => " Strava ",
        SettingsSelection::Credits => " Credits ",
    };

    let nav_block = Block::default()
        .title(nav_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if sidebar_focused {
            palette.accent
        } else {
            palette.muted
        }));

    let controls_block = Block::default()
        .title(ctl_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if content_focused {
            palette.accent
        } else {
            palette.muted
        }));

    frame.render_widget(nav_block, sidebar_area);
    frame.render_widget(controls_block, controls_area);

    let inner_sidebar = sidebar_area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let [
        _,
        appearance,
        preferences,
        parameters,
        bluetooth,
        system,
        user,
        strava,
        credits,
        _etc,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(inner_sidebar);

    // Must be some way to avoid using 100 lines for these labels
    let appearance_label = Paragraph::new(Line::from(Span::styled(
        arrow(
            "Appearance".to_string(),
            *selected == SettingsSelection::Appearance,
        ),
        get_item_style(
            selected,
            SettingsSelection::Appearance,
            sidebar_focused,
            &palette,
        ),
    )));

    let preferences_label = Paragraph::new(Line::from(Span::styled(
        arrow(
            "Preferences".to_string(),
            *selected == SettingsSelection::Preferences,
        ),
        get_item_style(
            selected,
            SettingsSelection::Preferences,
            sidebar_focused,
            &palette,
        ),
    )));

    let parameters_label = Paragraph::new(Line::from(Span::styled(
        arrow(
            "Parameters".to_string(),
            *selected == SettingsSelection::Parameters,
        ),
        get_item_style(
            selected,
            SettingsSelection::Parameters,
            sidebar_focused,
            &palette,
        ),
    )));

    let bluetooth_label = Paragraph::new(Line::from(Span::styled(
        arrow(
            "Bluetooth".to_string(),
            *selected == SettingsSelection::Bluetooth,
        ),
        get_item_style(
            selected,
            SettingsSelection::Bluetooth,
            sidebar_focused,
            &palette,
        ),
    )));

    let system_label = Paragraph::new(Line::from(Span::styled(
        arrow("System".to_string(), *selected == SettingsSelection::System),
        get_item_style(
            selected,
            SettingsSelection::System,
            sidebar_focused,
            &palette,
        ),
    )));

    let user_label = Paragraph::new(Line::from(Span::styled(
        arrow("User".to_string(), *selected == SettingsSelection::User),
        get_item_style(selected, SettingsSelection::User, sidebar_focused, &palette),
    )));

    let strava_label = Paragraph::new(Line::from(Span::styled(
        arrow("Strava".to_string(), *selected == SettingsSelection::Strava),
        get_item_style(
            selected,
            SettingsSelection::Strava,
            sidebar_focused,
            &palette,
        ),
    )));

    let credits_label = Paragraph::new(Line::from(Span::styled(
        arrow(
            "Credits".to_string(),
            *selected == SettingsSelection::Credits,
        ),
        get_item_style(
            selected,
            SettingsSelection::Credits,
            sidebar_focused,
            &palette,
        ),
    )));

    frame.render_widget(appearance_label, appearance);
    frame.render_widget(preferences_label, preferences);
    frame.render_widget(parameters_label, parameters);
    frame.render_widget(bluetooth_label, bluetooth);
    frame.render_widget(system_label, system);
    frame.render_widget(user_label, user);
    frame.render_widget(strava_label, strava);
    frame.render_widget(credits_label, credits);

    let inner_controls_area = controls_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });

    let content = match selected {
        SettingsSelection::Appearance => {
            let palette_name = app.settings.palette_name;
            let mut lines = vec![Line::from(""), Line::from("Available themes:")];
            for p in [
                PaletteName::CatppuccinMocha,
                PaletteName::CatppuccinFrappe,
                PaletteName::CatppuccinLatte,
                PaletteName::CatppuccinMacchiato,
                PaletteName::Nord,
            ] {
                let is_sel = p == palette_name;
                let style = if is_sel {
                    Style::default()
                        .fg(palette.text)
                        .bg(palette.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(palette.text)
                };
                lines.push(Line::from(vec![Span::styled(
                    format!("  {}  ", p.label()),
                    style,
                )]));
            }
            Paragraph::new(lines)
        }
        SettingsSelection::Preferences => {
            let st = &app.settings;
            let row = |idx: usize, label: &str, value: String| -> Line<'_> {
                let active = st.pref_cursor == idx;
                let marker = if active { ">" } else { " " };
                let display = format!("{marker} {label:<24}{value}");
                let style = if active && content_focused {
                    Style::default()
                        .fg(palette.base)
                        .bg(palette.accent)
                        .add_modifier(Modifier::BOLD)
                } else if active {
                    Style::default()
                        .fg(palette.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(palette.subtext)
                };
                Line::from(Span::styled(display, style))
            };
            let on_off = |b: bool| if b { "on" } else { "off" }.to_string();
            let hint = if content_focused {
                "Up/Down: select   Left/Right/Enter: change   Tab/Esc: sidebar"
            } else {
                "Tab/Right: edit preferences"
            };
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "Ride preferences. Changes apply and save immediately.",
                    Style::default().fg(palette.muted),
                )),
                Line::from(""),
                row(0, "ERG step (W)", format!("{}", st.erg_step_w)),
                row(1, "Control layout", st.control_layout.label().to_string()),
                row(2, "Auto-upload to Strava", on_off(st.auto_upload_strava)),
                row(3, "Confirm before quitting", on_off(st.confirm_quit)),
                Line::from(""),
                Line::from(Span::styled(
                    "Control layout picks the live dashboard focus (power / HR / balanced).",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(Span::styled(
                    "ERG step is how many watts +/- nudges the target during a ride.",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    hint,
                    Style::default()
                        .fg(palette.muted)
                        .add_modifier(Modifier::DIM),
                )),
            ])
        }
        SettingsSelection::Parameters => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("Wheel circumference: ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{:.2}", app.settings.wheel_circumference_m),
                        Style::default()
                            .fg(palette.accent)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" m", Style::default().fg(palette.muted)),
                ]),
                Line::from(vec![
                    Span::styled("FTP: ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{} W", &app.userdata().profile.ftp),
                        Style::default().fg(palette.text),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("Max HR: ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{} BPM", &app.userdata().profile.max_hr),
                        Style::default().fg(palette.text),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("Weight: ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{:.1} kg", &app.userdata().profile.weight),
                        Style::default().fg(palette.text),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("Height: ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{:.0} cm", &app.userdata().profile.height),
                        Style::default().fg(palette.text),
                    ),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "Wheel circumference used to convert trainer wheel revolutions",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(Span::styled(
                    "into speed/distance on the road.",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Adjust with Left/Right (1 m – 3 m).",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(Span::styled(
                    "Edit FTP/weight/height in Settings → User.",
                    Style::default().fg(palette.subtext),
                )),
            ];
            Paragraph::new(lines)
        }
        SettingsSelection::Bluetooth => {
            let (name, state) = app.connection();
            let state_label = state.label().to_string();
            let state_color = match &state {
                BleUiState::Connected => palette.green,
                BleUiState::Error(_) => palette.red,
                _ => palette.muted,
            };
            let detail = match &state {
                BleUiState::Error(e) => e.to_string(),
                _ => String::new(),
            };
            let mut lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("Trainer: ", Style::default().fg(palette.muted)),
                    Span::styled(name, Style::default().fg(palette.text)),
                ]),
                Line::from(vec![
                    Span::styled("Status:  ", Style::default().fg(palette.muted)),
                    Span::styled(state_label, Style::default().fg(state_color)),
                ]),
            ];
            // Strap row: an HR strap pairs as a second peripheral; while it is
            // live it is the authoritative heart-rate source.
            if app.strap_connected() {
                lines.push(Line::from(vec![
                    Span::styled("Strap:   ", Style::default().fg(palette.muted)),
                    Span::styled(app.strap_name.clone(), Style::default().fg(palette.text)),
                    Span::styled(
                        "  [CONNECTED]",
                        Style::default()
                            .fg(palette.green)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]));
            } else {
                lines.push(Line::from(vec![
                    Span::styled("Strap:   ", Style::default().fg(palette.muted)),
                    Span::styled(
                        "none — HR comes from the trainer",
                        Style::default().fg(palette.subtext),
                    ),
                ]));
            }
            if !detail.is_empty() {
                lines.push(Line::from(Span::styled(detail, palette.red)));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("Enter ", Style::default().fg(palette.secondary)),
                Span::styled(
                    "to re-scan for a trainer",
                    Style::default().fg(palette.muted),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                "Any BLE smart trainer pairs over the open Fitness Machine Service; an HR strap can pair as a second device.",
                Style::default().fg(palette.muted),
            )));
            lines.push(Line::from(""));
            let focus_hint = if content_focused {
                "Enter: scan  Tab/Left/Esc: sidebar"
            } else {
                "Up/Down: panel  Tab/Right: content"
            };
            lines.push(Line::from(Span::styled(
                focus_hint,
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::DIM),
            )));
            Paragraph::new(lines)
        }
        SettingsSelection::System => {
            let queue_len = strava::load_queue().len();
            let on_off = |b: bool| if b { "on" } else { "off" }.to_string();
            let row = |label: &str, value: String, color: Color| -> Line<'_> {
                Line::from(vec![
                    Span::styled(format!("{label:<15}"), Style::default().fg(palette.muted)),
                    Span::styled(value, Style::default().fg(color)),
                ])
            };
            let heading = |title: &str| {
                Line::from(Span::styled(
                    title.to_string(),
                    Style::default()
                        .fg(palette.accent)
                        .add_modifier(Modifier::BOLD),
                ))
            };
            let strava_state = if app.strava_connected {
                "connected"
            } else {
                "not linked"
            };
            let update = if app.update_notice.is_some() {
                "update available (see banner)".to_string()
            } else {
                "up to date / not checked".to_string()
            };
            let sys_hint = if content_focused {
                "Tab/Left/Esc: back to sidebar"
            } else {
                "Up/Down: panel   Tab/Right: content"
            };
            Paragraph::new(vec![
                Line::from(""),
                heading("Build"),
                row("Version", app.version().to_string(), palette.text),
                row(
                    "Theme",
                    app.settings.palette_name.label().to_string(),
                    palette.text,
                ),
                row("Update", update, palette.subtext),
                Line::from(""),
                heading("Ride defaults"),
                row(
                    "Wheel circ.",
                    format!("{:.3} m", app.settings.wheel_circumference_m),
                    palette.text,
                ),
                row(
                    "ERG step",
                    format!("{} W", app.settings.erg_step_w),
                    palette.text,
                ),
                row(
                    "Auto-upload",
                    on_off(app.settings.auto_upload_strava),
                    palette.text,
                ),
                row(
                    "Quit confirm",
                    on_off(app.settings.confirm_quit),
                    palette.text,
                ),
                Line::from(""),
                heading("Strava"),
                row(
                    "Status",
                    strava_state.to_string(),
                    if app.strava_connected {
                        palette.green
                    } else {
                        palette.muted
                    },
                ),
                row(
                    "Queue",
                    format!("{queue_len} pending upload(s)"),
                    palette.muted,
                ),
                Line::from(""),
                heading("Storage"),
                Line::from(Span::styled(
                    "  data/olympus.db  ·  data/.fit/  ·  data/workouts/",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Edit defaults in Settings → Preferences and Parameters.",
                    Style::default().fg(palette.subtext),
                )),
                Line::from(Span::styled(
                    sys_hint,
                    Style::default()
                        .fg(palette.muted)
                        .add_modifier(Modifier::DIM),
                )),
            ])
        }
        SettingsSelection::User => {
            let profile = &&app.userdata().profile;
            let st = &app.settings;
            let field_line = |label: &str, value: String, f: SettingsField| {
                let active = st.field == f;
                let focused = content_focused;
                let display = if active && st.editing {
                    format!("> {}: {}_", label, st.draft)
                } else if active {
                    format!("> {}: {}", label, value)
                } else {
                    format!("  {}: {}", label, value)
                };
                Line::from(vec![Span::styled(
                    display,
                    if active && focused {
                        if st.editing {
                            Style::default()
                                .fg(palette.base)
                                .bg(palette.accent)
                                .add_modifier(Modifier::BOLD)
                        } else {
                            Style::default()
                                .fg(palette.accent)
                                .add_modifier(Modifier::BOLD)
                        }
                    } else if active {
                        // Active field but content pane not focused — muted.
                        Style::default()
                            .fg(palette.secondary)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(palette.subtext)
                    },
                )])
            };
            let mut lines = vec![
                Line::from(""),
                Line::from(Span::styled(
                    "Edit rider profile. Changes apply live.",
                    Style::default().fg(palette.muted),
                )),
                Line::from(""),
            ];
            lines.push(field_line(
                "Name",
                profile.username.clone(),
                SettingsField::Name,
            ));
            lines.push(field_line(
                "Weight (kg)",
                format!("{:.1}", profile.weight),
                SettingsField::Weight,
            ));
            lines.push(field_line(
                "Height (cm)",
                format!("{:.1}", profile.height),
                SettingsField::Height,
            ));
            lines.push(field_line(
                "FTP (W)",
                format!("{}", profile.ftp),
                SettingsField::Ftp,
            ));
            lines.push(field_line(
                "Max HR (BPM)",
                format!("{}", profile.max_hr),
                SettingsField::MaxHr,
            ));
            lines.push(Line::from(""));
            // Focus-aware hint: tells the user which pane will react to arrows.
            let hint = if st.editing {
                "Editing: Enter to save, Esc to cancel, Backspace to delete"
            } else if content_focused {
                "Up/Down: field  Enter: edit  Tab/Left/Esc: sidebar"
            } else {
                "Up/Down: panel  Tab/Right: content  Enter: select"
            };
            lines.push(Line::from(Span::styled(
                hint,
                Style::default().fg(palette.muted),
            )));
            // Persistent global focus hint at the bottom of the User panel.
            lines.push(Line::from(Span::styled(
                "Tab toggles focus — highlighted pane receives arrow keys",
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::DIM),
            )));
            Paragraph::new(lines)
        }
        SettingsSelection::Strava => {
            let connected = app.strava_connected;
            let queue = strava::load_queue();
            let status_color = if connected {
                palette.green
            } else {
                palette.secondary
            };
            let status_label = if connected {
                "CONNECTED"
            } else {
                "NOT CONNECTED"
            };
            let mut lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("Status: ", Style::default().fg(palette.muted)),
                    Span::styled(
                        status_label,
                        Style::default()
                            .fg(status_color)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
            ];
            if connected {
                lines.push(Line::from(vec![
                    Span::styled("Token:  ", Style::default().fg(palette.muted)),
                    Span::styled(
                        "stored at data/user/strava.json",
                        Style::default().fg(palette.subtext),
                    ),
                ]));
                lines.push(Line::from(vec![
                    Span::styled("Queue:  ", Style::default().fg(palette.muted)),
                    Span::styled(
                        format!("{} pending", queue.len()),
                        Style::default().fg(palette.text),
                    ),
                ]));
                lines.push(Line::from(""));
                lines.push(Line::from(vec![
                    Span::styled("Enter ", Style::default().fg(palette.secondary)),
                    Span::styled("to disconnect", Style::default().fg(palette.muted)),
                ]));
            } else {
                lines.push(Line::from(Span::styled(
                    "No token — rides will be queued and uploaded later.",
                    Style::default().fg(palette.subtext),
                )));
                if !queue.is_empty() {
                    lines.push(Line::from(vec![
                        Span::styled("Queue:  ", Style::default().fg(palette.muted)),
                        Span::styled(
                            format!("{} pending", queue.len()),
                            Style::default().fg(palette.secondary),
                        ),
                    ]));
                }
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    "To connect:",
                    Style::default()
                        .fg(palette.text)
                        .add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(Span::styled(
                    "  1. Create a Strava API app at strava.com/settings/api",
                    Style::default().fg(palette.subtext),
                )));
                lines.push(Line::from(Span::styled(
                    "  2. Set STRAVA_CLIENT_ID + STRAVA_CLIENT_SECRET env vars",
                    Style::default().fg(palette.subtext),
                )));
                lines.push(Line::from(Span::styled(
                    "  3. Run: cargo run --bin strava-auth  (or use the helper)",
                    Style::default().fg(palette.subtext),
                )));
                lines.push(Line::from(Span::styled(
                    "  4. Paste the code — token saved to strava.json",
                    Style::default().fg(palette.subtext),
                )));
                lines.push(Line::from(""));
                lines.push(Line::from(vec![
                    Span::styled("c ", Style::default().fg(palette.secondary)),
                    Span::styled(
                        "to refresh status after auth",
                        Style::default().fg(palette.muted),
                    ),
                ]));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "On Save, FIT uploads automatically; offline goes to queue and retries next boot.",
                Style::default().fg(palette.muted),
            )));
            if let Some(msg) = &app.strava_status {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    msg.clone(),
                    Style::default().fg(palette.accent),
                )));
            }
            lines.push(Line::from(""));
            let strava_hint = if content_focused {
                "Enter: disconnect  Tab/Left/Esc: sidebar"
            } else {
                "Up/Down: panel  Tab/Right: content"
            };
            lines.push(Line::from(Span::styled(
                strava_hint,
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::DIM),
            )));
            Paragraph::new(lines)
        }
        SettingsSelection::Credits => {
            let lines = vec![
                Line::from(" "),
                Line::from(vec![
                    Span::styled(
                        " OLYMPUS ",
                        Style::default()
                            .fg(palette.accent)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" - ", Style::default().fg(palette.secondary)),
                    Span::styled(
                        " The free Triathlon Ecosystem ",
                        Style::default().fg(palette.subtext),
                    ),
                ]),
                Line::from(" "),
                Line::from(Span::styled(" ----- ", Style::default().fg(palette.muted))),
                Line::from(" "),
                Line::from(Span::styled(
                    " Copyright (C) 2026 - Simon Stordal Amundgård ",
                    Style::default().fg(palette.text),
                )),
                Line::from(Span::styled(
                    "Draconis Engineering",
                    Style::default().fg(palette.subtext),
                )),
            ];
            Paragraph::new(lines).alignment(Alignment::Center)
        }
    };

    frame.render_widget(content, inner_controls_area);
}

fn devices_draw(frame: &mut Frame, area: Rect, app: &App) {
    fn get_item_style(
        selected: &DevicesSelection,
        selection: DevicesSelection,
        sidebar_focused: bool,
        palette: &Palette,
    ) -> Style {
        if *selected == selection {
            if sidebar_focused {
                Style::default()
                    .fg(palette.base)
                    .bg(palette.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(palette.base)
                    .bg(palette.secondary)
                    .add_modifier(Modifier::BOLD)
            }
        } else {
            Style::default()
                .fg(palette.subtext)
                .add_modifier(Modifier::DIM)
        }
    }

    fn display_name(s: String, selected: bool) -> String {
        if selected {
            format!(" > {s}   ")
        } else {
            format!("   {s}   ")
        }
    }

    let [sidebar_area, controls_area] =
        Layout::horizontal([Constraint::Percentage(25), Constraint::Percentage(75)]).areas(area);

    let selected = app.selections().devices();
    let palette = app.settings.palette();
    let focus = app.settings.focus;
    let sidebar_focused = focus == Focus::Sidebar;
    let content_focused = focus == Focus::Content;
    let nav_title = " Devices ";
    let ctl_title = match selected {
        DevicesSelection::Trainers => " Trainers ",
        DevicesSelection::HRMs => " Heart Rate Monitors ",
    };

    let nav_block = Block::default()
        .title(nav_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if sidebar_focused {
            palette.accent
        } else {
            palette.muted
        }));

    let ctl_block = Block::default()
        .title(ctl_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if content_focused {
            palette.accent
        } else {
            palette.muted
        }));

    frame.render_widget(nav_block, sidebar_area);
    frame.render_widget(ctl_block, controls_area);

    let inner_sidebar = sidebar_area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let [_, trainers, hrms, _etc] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(inner_sidebar);

    let trainertxt = Paragraph::new(Line::from(vec![Span::styled(
        display_name(
            "Trainers".to_string(),
            *selected == DevicesSelection::Trainers,
        ),
        get_item_style(
            selected,
            DevicesSelection::Trainers,
            sidebar_focused,
            &palette,
        ),
    )]));

    let hrmtxt = Paragraph::new(Line::from(vec![Span::styled(
        display_name(
            "HR Monitors".to_string(),
            *selected == DevicesSelection::HRMs,
        ),
        get_item_style(selected, DevicesSelection::HRMs, sidebar_focused, &palette),
    )]));

    frame.render_widget(trainertxt, trainers);
    frame.render_widget(hrmtxt, hrms);

    let inner_controls_area = controls_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });

    let (conn_name, state) = app.connection();
    let state_label = state.label().to_string();
    let state_color = match &state {
        BleUiState::Connected => palette.green,
        BleUiState::Error(_) => palette.red,
        BleUiState::Scanning | BleUiState::Connecting => palette.secondary,
        _ => palette.muted,
    };
    let scan_note = match &state {
        BleUiState::Idle => "Waiting to scan.",
        BleUiState::Scanning => "Scanning for nearby trainers and straps...",
        BleUiState::Connecting => "Found a device — connecting...",
        BleUiState::Connected => "Ready to ride.",
        BleUiState::Error(_) => "Scan failed — press Enter to retry.",
    };
    let hint = if content_focused {
        "Enter/r: re-scan   Tab/Esc: sidebar   Up/Down: panel"
    } else {
        "Up/Down: panel   Tab: open content"
    };
    let status_line = |label: &str, value: String, color: Color| {
        Line::from(vec![
            Span::styled(format!("{label:<11}"), Style::default().fg(palette.muted)),
            Span::styled(value, Style::default().fg(color)),
        ])
    };
    let device_row = |d: &super::ble::DiscoveredDevice, connected: bool| -> Line<'_> {
        let mut spans = vec![
            Span::styled("  - ", Style::default().fg(palette.secondary)),
            Span::styled(d.name.clone(), Style::default().fg(palette.text)),
            Span::styled(
                format!("  {}  {}", d.role.label(), d.address),
                Style::default().fg(palette.muted),
            ),
        ];
        if connected {
            spans.push(Span::styled(
                "  [CONNECTED]",
                Style::default()
                    .fg(palette.green)
                    .add_modifier(Modifier::BOLD),
            ));
        }
        Line::from(spans)
    };

    let content = match selected {
        DevicesSelection::Trainers => {
            let trainers: Vec<_> = app
                .discovered_devices
                .iter()
                .filter(|d| d.role == DeviceRole::Trainer)
                .collect();
            let mut lines = vec![
                Line::from(""),
                Line::from(Span::styled(
                    "Smart trainer (Fitness Machine Service / ERG control)",
                    Style::default()
                        .fg(palette.accent)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                status_line(
                    "Trainer",
                    if conn_name.is_empty() {
                        "none".to_string()
                    } else {
                        conn_name.clone()
                    },
                    palette.text,
                ),
                status_line("Status", state_label.clone(), state_color),
                Line::from(Span::styled(
                    scan_note,
                    Style::default().fg(palette.subtext),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Discovered trainers",
                    Style::default()
                        .fg(palette.text)
                        .add_modifier(Modifier::BOLD),
                )),
            ];
            if trainers.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  none seen yet — press Enter to scan",
                    Style::default().fg(palette.muted),
                )));
            } else {
                for d in &trainers {
                    let connected = !conn_name.is_empty() && d.name == conn_name;
                    lines.push(device_row(d, connected));
                }
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Olympus pairs the first trainer it finds and drives it with ERG.",
                Style::default().fg(palette.subtext),
            )));
            lines.push(Line::from(Span::styled(
                "Re-scanning drops the current trainer and searches again.",
                Style::default().fg(palette.subtext),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                hint,
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::DIM),
            )));
            Paragraph::new(lines)
        }
        DevicesSelection::HRMs => {
            let straps: Vec<_> = app
                .discovered_devices
                .iter()
                .filter(|d| d.role == DeviceRole::Strap)
                .collect();
            let mut lines = vec![
                Line::from(""),
                Line::from(Span::styled(
                    "Heart-rate monitor (Bluetooth Heart Rate Service)",
                    Style::default()
                        .fg(palette.accent)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                status_line(
                    "Strap",
                    if app.strap_connected() {
                        app.strap_name.clone()
                    } else {
                        "none".to_string()
                    },
                    palette.text,
                ),
                status_line(
                    "Heart rate",
                    if app.strap_connected() {
                        format!("{} bpm (live)", app.livedata.crnt_hr)
                    } else if conn_name.is_empty() {
                        "no source".to_string()
                    } else {
                        "from trainer".to_string()
                    },
                    if app.strap_connected() {
                        palette.green
                    } else {
                        palette.muted
                    },
                ),
                status_line("Status", state_label.clone(), state_color),
                Line::from(Span::styled(
                    scan_note,
                    Style::default().fg(palette.subtext),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Discovered heart-rate monitors",
                    Style::default()
                        .fg(palette.text)
                        .add_modifier(Modifier::BOLD),
                )),
            ];
            if straps.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  none seen yet — press Enter to scan",
                    Style::default().fg(palette.muted),
                )));
            } else {
                for d in &straps {
                    let connected = app.strap_connected() && d.name == app.strap_name;
                    lines.push(device_row(d, connected));
                }
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "A strap pairs as a second device and takes over as the",
                Style::default().fg(palette.subtext),
            )));
            lines.push(Line::from(Span::styled(
                "authoritative heart-rate source when connected.",
                Style::default().fg(palette.subtext),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                hint,
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::DIM),
            )));
            Paragraph::new(lines)
        }
    };
    frame.render_widget(content, inner_controls_area);
}

/// Draws the session detail screen, showing the power replay chart and session summary.
fn session_detail_draw(frame: &mut Frame, main_area: Rect, app: &App) {
    let palette = app.settings.palette();
    let muted = palette.muted;
    let text = palette.text;
    let accent = palette.accent;
    let secondary = palette.secondary;

    let Some(detail) = app.session_detail.as_ref() else {
        frame.render_widget(
            Paragraph::new("No session selected.").block(Block::default().borders(Borders::ALL)),
            main_area,
        );
        return;
    };
    let s = &detail.session;

    // Left: summary table. Right/bottom: power replay chart.
    let [summary_area, chart_area] =
        Layout::vertical([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(main_area);

    let row = |label: &str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label:<16}"), Style::default().fg(muted)),
            Span::styled(value, Style::default().fg(text)),
        ])
    };

    let summary = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                " Session ",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(s.recorded_at.clone(), Style::default().fg(muted)),
        ]),
        Line::from(Span::styled(
            format!("  {}", s.filename),
            Style::default().fg(muted),
        )),
        Line::from(""),
        row("Distance", format!("{:.2} km", s.total_distance)),
        row("Calories", format!("{:.0} kcal", s.total_calories)),
        row("Avg Power", format!("{} W", s.avg_power)),
        row("Max Power", format!("{} W", s.max_power)),
        row("Avg HR", format!("{} bpm", s.avg_heart_rate)),
        row("Max HR", format!("{} bpm", s.max_heart_rate)),
        Line::from(""),
        Line::from(vec![
            Span::styled("[Esc]", Style::default().fg(secondary)),
            Span::styled(" back to sessions", Style::default().fg(muted)),
        ]),
    ])
    .block(Block::default().borders(Borders::ALL).title(" Summary "));

    frame.render_widget(summary, summary_area);

    // Power(t) replay from the per-second samples.
    let points: Vec<(f64, f64)> = detail
        .samples
        .iter()
        .enumerate()
        .map(|(i, smp)| (i as f64, smp.power as f64))
        .collect();
    let chart_block = Block::default()
        .borders(Borders::ALL)
        .title(" Power (W) — replay ");
    if points.is_empty() {
        frame.render_widget(
            Paragraph::new("  No per-second samples stored for this ride.").block(chart_block),
            chart_area,
        );
        return;
    }
    let max_y = (points.iter().map(|(_, y)| *y).fold(0.0, f64::max) * 1.2).max(100.0);
    let chart = line_chart(&points, accent, &palette, max_y).block(chart_block);
    frame.render_widget(chart, chart_area);
}

/// Draws the Stats screen, showing aggregate statistics for all rides.
fn stats_draw(frame: &mut Frame, main_area: Rect, app: &App) {
    let _selected = app.selections().stats();
    let palette = app.settings.palette();
    let muted = palette.muted;
    let text = palette.text;
    let subtext = palette.subtext;
    let accent = palette.accent;
    let secondary = palette.secondary;
    let green = palette.green;

    let summary: &data::StatsSummary = &app.stats.summary;

    let [l, vol_area] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)])
            .areas(main_area);

    let [bar_area, pr_area] =
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(l);

    // --- Weekly TSS bars (last 8 weeks, oldest -> newest) ---
    let max_tss = summary
        .weeks
        .iter()
        .map(|w| w.tss)
        .fold(0.0, f64::max)
        .max(1.0);
    let bar_w = bar_area.width.max(1) as usize;
    let mut bar_lines = vec![Line::from(vec![
        Span::styled(
            " Training Stress Score ",
            Style::default().fg(accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled("(last 8 weeks)", Style::default().fg(muted)),
    ])];

    for w in &summary.weeks {
        let width = ((w.tss / max_tss) * (bar_w as f64 - 10.0)).round().max(1.0) as usize;
        let bar: String = "█".repeat(width.min(bar_w.saturating_sub(10).max(1)));
        bar_lines.push(Line::from(vec![
            Span::styled(format!("{:<6} ", w.label), Style::default().fg(subtext)),
            Span::styled(bar, Style::default().fg(green)),
            Span::styled(format!(" {:>4.0}", w.tss), Style::default().fg(muted)),
        ]));
    }

    frame.render_widget(
        Paragraph::new(bar_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" TSS ")
                .fg(muted),
        ),
        bar_area,
    );

    // --- Power curve: best 1m / 5m / 20m average ---
    let pr_span = |v: u16| {
        if v > 0 {
            Span::styled(format!("{v:>6} W"), Style::default().fg(accent))
        } else {
            Span::styled(format!("{v:>6} W"), Style::default().fg(muted))
        }
    };
    let pr_line = Line::from(vec![
        Span::styled("Best 1m  ", Style::default().fg(muted)),
        pr_span(summary.best_1m),
        Span::styled("   Best 5m  ", Style::default().fg(muted)),
        pr_span(summary.best_5m),
        Span::styled("   Best 20m ", Style::default().fg(muted)),
        pr_span(summary.best_20m),
    ]);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                " Power Curve (PR) ",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )),
            pr_line,
            Line::from(""),
            Line::from(vec![
                Span::styled("[d]", Style::default().fg(secondary)),
                Span::styled(" main menu", Style::default().fg(subtext)),
            ]),
        ])
        .block(Block::default().borders(Borders::ALL).title(" Stats ")),
        pr_area,
    );

    // --- Volume: total km + hours ---
    let vol_lines = vec![
        Line::from(vec![
            Span::styled(" Total time  ", Style::default().fg(muted)),
            Span::styled(
                format!("{:>6.2} h", summary.total_hours),
                Style::default().fg(text),
            ),
        ]),
        Line::from(vec![
            Span::styled(" Total dist  ", Style::default().fg(muted)),
            Span::styled(
                format!("{:>6.2} km", summary.total_km),
                Style::default().fg(text),
            ),
        ]),
        Line::from(vec![
            Span::styled(" Volume      ", Style::default().fg(muted)),
            Span::styled(
                format!(
                    "{:.2} km/h",
                    summary.total_km / summary.total_hours.max(0.001)
                ),
                Style::default().fg(text),
            ),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(vol_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Volume ")
                .fg(muted),
        ),
        vol_area,
    );
}

/// Main drawing function
pub fn draw(frame: &mut Frame, app: &App) {
    let full = frame.area();
    let footer = footer(app.screen(), app);
    let [main_area, footer_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(frame.area());

    frame.render_widget(footer, footer_area);

    match app.screen() {
        Screen::Main => main_draw(frame, main_area, app),
        Screen::Control => active_control_draw(frame, main_area, app),
        Screen::Database => database_draw(frame, main_area, app),
        Screen::Settings => settings_draw(frame, main_area, app),
        Screen::Devices => devices_draw(frame, main_area, app),
        Screen::Stats => stats_draw(frame, main_area, app),
        Screen::SessionDetail => session_detail_draw(frame, main_area, app),
        Screen::MakeWorkout => make_workout_draw(frame, main_area, app),
    };

    if let Some(notice) = &app.update_notice {
        let palette = app.settings.palette();
        let banner_area = Rect {
            x: full.x,
            y: full.y,
            width: full.width,
            height: 1,
        };
        let banner = Paragraph::new(Line::from(vec![
            Span::styled(
                " \u{25B2} ",
                Style::default()
                    .fg(palette.secondary)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(notice.clone(), Style::default().fg(palette.secondary)),
            Span::styled("  [Esc/u dismiss]", Style::default().fg(palette.muted)),
        ]))
        .style(Style::default().bg(palette.base))
        .alignment(Alignment::Center);
        frame.render_widget(banner, banner_area);
    }

    // Overlays (rendered on top of everything).
    if app.ride == RideState::Summary {
        render_summary(frame, app, full);
    } else if app.confirm_quit {
        render_confirm_quit(frame, full, app);
    }

    if app.help_open {
        render_help(frame, full, app);
    }
}
