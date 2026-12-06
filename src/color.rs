/*
 * Color palettes, etc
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

use ratatui::style::Color;
use serde::{Deserialize, Serialize};

/// Available color themes. Stored in settings.json so the rider's choice
/// persists across launches.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PaletteName {
    #[default]
    CatppuccinMocha,
    CatppuccinFrappe,
    CatppuccinLatte,
    CatppuccinMacchiato,
    Nord,
}

#[allow(dead_code)]
impl PaletteName {
    /// Human-readable label for the settings menu.
    pub const fn label(self) -> &'static str {
        match self {
            PaletteName::CatppuccinMocha => "Catppuccin Mocha",
            PaletteName::CatppuccinFrappe => "Catppuccin Frappe",
            PaletteName::CatppuccinLatte => "Catppuccin Latte",
            PaletteName::CatppuccinMacchiato => "Catppuccin Macchiato",
            PaletteName::Nord => "Nord",
        }
    }

    /// Resolve to a concrete `Palette`.
    pub const fn to_palette(self) -> Palette {
        match self {
            PaletteName::CatppuccinMocha => Palette::catppuccin_mocha(),
            PaletteName::CatppuccinFrappe => Palette::catppuccin_frappe(),
            PaletteName::CatppuccinLatte => Palette::catppuccin_latte(),
            PaletteName::CatppuccinMacchiato => Palette::catppuccin_macchiato(),
            PaletteName::Nord => Palette::nord(),
        }
    }

    /// Cycle to the next theme, wrapping around.
    pub fn next(self) -> Self {
        match self {
            PaletteName::CatppuccinMocha => PaletteName::CatppuccinFrappe,
            PaletteName::CatppuccinFrappe => PaletteName::CatppuccinLatte,
            PaletteName::CatppuccinLatte => PaletteName::CatppuccinMacchiato,
            PaletteName::CatppuccinMacchiato => PaletteName::Nord,
            PaletteName::Nord => PaletteName::CatppuccinMocha,
        }
    }

    /// Cycle to the previous theme, wrapping around.
    pub fn prev(self) -> Self {
        match self {
            PaletteName::CatppuccinMocha => PaletteName::Nord,
            PaletteName::CatppuccinFrappe => PaletteName::CatppuccinMocha,
            PaletteName::CatppuccinLatte => PaletteName::CatppuccinFrappe,
            PaletteName::CatppuccinMacchiato => PaletteName::CatppuccinLatte,
            PaletteName::Nord => PaletteName::CatppuccinMacchiato,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    // Surfaces (Layered backgrounds)
    pub base: Color,    // Main app background
    pub surface: Color, // Elevated panels, modals, or selected rows

    // Typography (3-tier hierarchy)
    pub text: Color,    // Primary readable content
    pub subtext: Color, // Secondary labels, timestamps, inactive tabs
    pub muted: Color,   // Disabled items, hints, subtle dividers

    // Borders & Accents
    pub border: Color,    // Unfocused pane borders
    pub accent: Color,    // Focused borders, active highlights, primary actions
    pub secondary: Color, // Tags, badges, secondary highlights

    // Scales (HRZs, PWRZs)
    pub magenta: Color, // Z7
    pub pink: Color,    // Z6
    pub red: Color,     // Z5
    pub yellow: Color,  // Z4
    pub green: Color,   // Z3
    pub blue: Color,    // Z2
    pub gray: Color,    // Z1
}

#[allow(dead_code)]
impl Palette {
    pub fn from_rgb_array(
        [
            base,
            surface,
            text,
            subtext,
            muted,
            border,
            accent,
            secondary,
            magenta,
            pink,
            red,
            yellow,
            green,
            blue,
            gray,
        ]: [Color; 15],
    ) -> Self {
        Self {
            base,
            surface,
            text,
            subtext,
            muted,
            border,
            accent,
            secondary,
            magenta,
            pink,
            red,
            yellow,
            green,
            blue,
            gray,
        }
    }

    pub const fn catppuccin_mocha() -> Self {
        Self {
            base: Color::Rgb(30, 30, 46),         // #1e1e2e
            surface: Color::Rgb(49, 50, 68),      // #313244
            text: Color::Rgb(205, 214, 244),      // #cdd6f4
            subtext: Color::Rgb(166, 173, 200),   // #a6adc8
            muted: Color::Rgb(108, 112, 134),     // #6c7086
            border: Color::Rgb(69, 71, 90),       // #45475a
            accent: Color::Rgb(137, 180, 250),    // #89b4fa
            secondary: Color::Rgb(243, 139, 168), // #f38ba8
            magenta: Color::Rgb(203, 166, 247),   // #cba6f7
            pink: Color::Rgb(245, 194, 231),      // #f5c2e7
            red: Color::Rgb(243, 139, 168),       // #f38ba8
            yellow: Color::Rgb(249, 226, 175),    // #f9e2af
            green: Color::Rgb(166, 227, 161),     // #a6e3a1
            blue: Color::Rgb(137, 180, 250),      // #89b4fa
            gray: Color::Rgb(108, 112, 134),      // #6c7086
        }
    }

    pub const fn catppuccin_frappe() -> Self {
        Self {
            base: Color::Rgb(30, 30, 46),         // #1e1e2e
            surface: Color::Rgb(49, 50, 68),      // #313244
            text: Color::Rgb(205, 214, 244),      // #cdd6f4
            subtext: Color::Rgb(166, 173, 200),   // #a6adc8
            muted: Color::Rgb(108, 112, 134),     // #6c7086
            border: Color::Rgb(69, 71, 90),       // #45475a
            accent: Color::Rgb(166, 227, 161),    // #a6e3a1 (green accent)
            secondary: Color::Rgb(243, 139, 168), // #f38ba8
            magenta: Color::Rgb(203, 166, 247),   // #cba6f7
            pink: Color::Rgb(245, 194, 231),      // #f5c2e7
            red: Color::Rgb(243, 139, 168),       // #f38ba8
            yellow: Color::Rgb(249, 226, 175),    // #f9e2af
            green: Color::Rgb(166, 227, 161),     // #a6e3a1
            blue: Color::Rgb(137, 180, 250),      // #89b4fa
            gray: Color::Rgb(108, 112, 134),      // #6c7086
        }
    }

    pub const fn catppuccin_latte() -> Self {
        Self {
            base: Color::Rgb(245, 245, 247),      // #f5f5f7
            surface: Color::Rgb(229, 229, 234),   // #e5e5ea
            text: Color::Rgb(46, 52, 64),         // #2e3440
            subtext: Color::Rgb(76, 86, 106),     // #4c566a
            muted: Color::Rgb(129, 144, 168),     // #81a1c1
            border: Color::Rgb(166, 173, 200),    // #a6adc8
            accent: Color::Rgb(137, 180, 250),    // #89b4fa
            secondary: Color::Rgb(203, 166, 247), // #cba6f7
            magenta: Color::Rgb(203, 166, 247),   // #cba6f7
            pink: Color::Rgb(245, 194, 231),      // #f5c2e7
            red: Color::Rgb(191, 97, 106),        // #bf616a
            yellow: Color::Rgb(235, 203, 139),    // #ebcb8b
            green: Color::Rgb(163, 190, 140),     // #a3be8c
            blue: Color::Rgb(137, 180, 250),      // #89b4fa
            gray: Color::Rgb(129, 144, 168),      // #81a1c1
        }
    }

    pub const fn catppuccin_macchiato() -> Self {
        Self {
            base: Color::Rgb(24, 24, 37),         // #181825
            surface: Color::Rgb(30, 30, 46),      // #1e1e2e
            text: Color::Rgb(230, 230, 246),      // #e6e6f6
            subtext: Color::Rgb(187, 190, 212),   // #bbbec4
            muted: Color::Rgb(139, 143, 164),     // #8b8fa4
            border: Color::Rgb(69, 71, 90),       // #45475a
            accent: Color::Rgb(137, 180, 250),    // #89b4fa
            secondary: Color::Rgb(243, 139, 168), // #f38ba8
            magenta: Color::Rgb(203, 166, 247),   // #cba6f7
            pink: Color::Rgb(245, 194, 231),      // #f5c2e7
            red: Color::Rgb(243, 139, 168),       // #f38ba8
            yellow: Color::Rgb(249, 226, 175),    // #f9e2af
            green: Color::Rgb(166, 227, 161),     // #a6e3a1
            blue: Color::Rgb(137, 180, 250),      // #89b4fa
            gray: Color::Rgb(139, 143, 164),      // #8b8fa4
        }
    }

    pub const fn nord() -> Self {
        Self {
            base: Color::Rgb(46, 52, 64),         // #2e3440
            surface: Color::Rgb(59, 66, 82),      // #3b4252
            text: Color::Rgb(216, 222, 233),      // #d8dee9
            subtext: Color::Rgb(143, 148, 166),   // #8fbcbb
            muted: Color::Rgb(76, 86, 106),       // #4c566a
            border: Color::Rgb(59, 66, 82),       // #3b4252
            accent: Color::Rgb(136, 192, 208),    // #88c0d0
            secondary: Color::Rgb(187, 190, 212), // #bbbec4
            magenta: Color::Rgb(198, 144, 189),   // #c690bd
            pink: Color::Rgb(225, 158, 164),      // #e19ea4
            red: Color::Rgb(191, 97, 106),        // #bf616a
            yellow: Color::Rgb(235, 203, 139),    // #ebcb8b
            green: Color::Rgb(163, 190, 140),     // #a3be8c
            blue: Color::Rgb(136, 192, 208),      // #88c0d0
            gray: Color::Rgb(76, 86, 106),        // #4c566a
        }
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::catppuccin_mocha()
    }
}
