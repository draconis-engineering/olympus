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
}

impl Default for Palette {
    fn default() -> Self {
        Self::catppuccin_mocha()
    }
}
