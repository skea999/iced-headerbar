// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! iced theme conversion and COSMIC-style header bar widget styles.

use iced::theme::Palette;
use iced::widget::{button, container};
use iced::{Background, Border, Color, Theme, border::Radius};

use crate::color::parse_hex;
use crate::gtk4::{Gtk4Appearance, Gtk4Colors};

const HOVER_ALPHA: f32 = 0.10;
const PRESSED_ALPHA: f32 = 0.16;

/// Parse a `#rgb`/`#rgba`/`#rrggbb`/`#rrggbbaa` color into an iced color.
///
/// Hex digits are accepted in either ASCII case. Invalid or unsupported
/// values return `None`; opaque colors use RGB and transparent colors keep
/// their alpha channel.
#[must_use]
pub fn parse_color(value: &str) -> Option<Color> {
    let rgba = parse_hex(value)?;
    if rgba.alpha == u8::MAX {
        Some(Color::from_rgb8(rgba.red, rgba.green, rgba.blue))
    } else {
        Some(Color::from_rgba8(
            rgba.red,
            rgba.green,
            rgba.blue,
            f32::from(rgba.alpha) / 255.0,
        ))
    }
}

/// Convert a complete GTK4 palette into the custom `gtk4` iced theme.
fn custom_theme(colors: &Gtk4Colors) -> Option<Theme> {
    let palette = Palette {
        background: parse_color(&colors.background)?,
        text: parse_color(&colors.foreground)?,
        primary: parse_color(&colors.primary)?,
        success: parse_color(&colors.success)?,
        warning: parse_color(&colors.warning)?,
        danger: parse_color(&colors.error)?,
    };
    Some(Theme::custom("gtk4", palette))
}

/// Select the iced theme for a GTK4 appearance.
///
/// A complete `gtk.css` palette wins, including when the appearance is marked
/// absent or dark. Otherwise a present GTK4 configuration with `dark == false`
/// uses [`Theme::Light`]; missing or dark configuration uses [`Theme::Dark`].
/// Invalid color strings in `colors` also fall back to the light/dark rule.
#[must_use]
pub fn iced_theme(appearance: &Gtk4Appearance) -> Theme {
    if let Some(colors) = appearance.colors.as_ref()
        && let Some(theme) = custom_theme(colors)
    {
        return theme;
    }
    if appearance.present && !appearance.dark {
        Theme::Light
    } else {
        Theme::Dark
    }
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
