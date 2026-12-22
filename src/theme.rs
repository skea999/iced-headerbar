// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! iced theme conversion and header bar widget styles.

use iced::theme::Palette;
use iced::widget::{button, container};
use iced::{Border, Color, Theme};

use crate::color::parse_hex;
use crate::gtk4::{Gtk4Appearance, Gtk4Colors};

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

/// Client-side header bar container style derived from the extended palette.
///
/// Uses `background.strong` for both background and text, with the supplied
/// border radius in logical pixels.
#[must_use]
pub fn header_bar_style(theme: &Theme, radius: f32) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.strong.color.into()),
        text_color: Some(palette.background.strong.text),
        border: Border {
            radius: radius.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// Header bar window-control button style.
///
/// Close buttons use the danger accent while hovered or pressed; other
/// controls use the weak background for hover/press. Active and disabled
/// controls have no background and use the header text color. The supplied
/// border radius is applied in logical pixels.
#[must_use]
pub fn header_button_style(
    theme: &Theme,
    status: button::Status,
    close: bool,
    radius: f32,
) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text_color) = if close {
        match status {
            button::Status::Hovered | button::Status::Pressed => {
                (Some(palette.danger.base.color), palette.danger.base.text)
            }
            button::Status::Active | button::Status::Disabled => {
                (None, palette.background.strong.text)
            }
        }
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => (
                Some(palette.background.weak.color),
                palette.background.weak.text,
            ),
            button::Status::Active | button::Status::Disabled => {
                (None, palette.background.strong.text)
            }
        }
    };
    button::Style {
        background: background.map(Into::into),
        text_color,
        border: Border {
            radius: radius.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}
