// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! iced theme conversion and COSMIC-style header bar widget styles.

use iced::widget::{button, container};
use iced::{Background, Border, Color, Theme, border::Radius};

use iced_gtk_theme::Gtk4Appearance;
pub use iced_gtk_theme::parse_color;

const HOVER_ALPHA: f32 = 0.10;
const PRESSED_ALPHA: f32 = 0.16;

/// Select the iced theme for a GTK4 appearance.
///
/// Delegates to [`iced_gtk_theme::theme_for_appearance`] so header and body
/// share the same GTK4-tinted palette and Light/Dark fallback rule.
#[must_use]
pub fn iced_theme(appearance: &Gtk4Appearance) -> Theme {
    iced_gtk_theme::theme_for_appearance(appearance)
}

/// Transparent COSMIC-style header bar surface with only the top corners
/// rounded; the bottom edge stays flush with the window body.
///
/// The bottom corners always have radius `0`. The surface paints no
/// background so the window's rounded background shows through.
#[must_use]
pub fn header_bar_style(theme: &Theme, radius: f32) -> container::Style {
    container::Style {
        background: None,
        text_color: Some(theme.palette().text),
        border: Border {
            radius: Radius {
                top_left: radius,
                top_right: radius,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// COSMIC-style pill window-control button style.
///
/// Controls are transparent at rest, show a faint text-colour overlay on
/// hover, and a stronger overlay while pressed. Active and disabled controls
/// paint no background. The supplied `radius` is applied in logical pixels.
#[must_use]
pub fn header_button_style(theme: &Theme, status: button::Status, radius: f32) -> button::Style {
    let text_color = theme.palette().text;
    let alpha = match status {
        button::Status::Hovered => HOVER_ALPHA,
        button::Status::Pressed => PRESSED_ALPHA,
        button::Status::Active | button::Status::Disabled => 0.0,
    };
    let background = (alpha > 0.0).then_some(Background::Color(Color {
        a: alpha,
        ..text_color
    }));
    button::Style {
        background,
        text_color,
        border: Border {
            radius: radius.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}
