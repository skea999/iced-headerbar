#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Reusable client-side iced header bar and GTK4 appearance reader.
//!
//! The crate reads GTK4's `settings.ini` and `gtk.css` with pure Rust parsing
//! and exposes a framework-free button layout and appearance model. Its
//! optional `widget` feature adds the iced header bar widget and theme
//! conversion; without that feature the crate has no iced dependency.
//!
//! # Features
//!
//! - `widget` (default): enables [`HeaderBar`], [`iced_theme`],
//!   [`parse_color`], [`header_bar_style`], and [`header_button_style`], with
//!   `iced` as an optional dependency.
//! - `--no-default-features`: builds only the pure GTK4 reader, layout parser,
//!   and [`Gtk4Colors`] with no `iced` dependency.
//!
//! Use [`read_gtk4_appearance`] with a caller-resolved config root, then pass
//! [`Gtk4Appearance::buttons`] to [`HeaderBar`] and the appearance to
//! [`iced_theme`]. Cache the appearance in application state instead of
//! reading per frame.

mod color;
pub mod gtk4;
#[cfg(feature = "widget")]
pub mod header;
pub mod layout;
#[cfg(feature = "widget")]
pub mod theme;

pub use gtk4::{Gtk4Appearance, Gtk4Colors, read_gtk4_appearance};
#[cfg(feature = "widget")]
pub use header::{CONTROL_RADIUS, CONTROL_SIZE, HEADER_HEIGHT, HEADER_RADIUS, HeaderBar};
pub use layout::{WindowButton, WindowButtonLayout};
#[cfg(feature = "widget")]
pub use theme::{header_bar_style, header_button_style, iced_theme, parse_color};
