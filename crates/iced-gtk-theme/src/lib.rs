#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Pure GTK4 appearance reader and sober COSMIC/GNOME-style iced theme.
//!
//! The crate reads GTK4's `settings.ini` and `gtk.css` with pure Rust parsing
//! and converts the extracted six-color palette into an extended iced theme
//! plus generic widget styles. Without the default `theme` feature it exposes
//! only the framework-free reader, color parser, and layout model.

mod color;
pub mod gtk4;
pub mod layout;
#[cfg(feature = "theme")]
pub mod theme;

pub use gtk4::{Gtk4Appearance, Gtk4Colors, read_gtk4_appearance};
pub use layout::{WindowButton, WindowButtonLayout};
#[cfg(feature = "theme")]
pub use theme::{
    HEADING_FONT, WINDOW_RADIUS, content_card, danger_button, divider, error_banner, input_style,
    muted_text_color, muted_text_style, nav_button, notice_banner, parse_color, pick_list_style,
    primary_button, sidebar_button, sidebar_panel, status_bar, theme_for_appearance,
    window_background_style,
};
