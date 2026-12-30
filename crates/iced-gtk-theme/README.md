# iced-gtk-theme

Pure GTK4 appearance reader and shared COSMIC/GNOME-style theme for
[iced](https://iced.rs) 0.14 applications.

- Reads `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` and
  `gtk-4.0/gtk.css` (including bounded local same-directory CSS `@import`s)
  with bounded, no-follow Rust readers; no GTK/C bindings and no `unsafe`.
- Resolves local same-directory CSS `@import` files with bounded no-follow
  reads, and infers dark mode from the background color when `color-scheme` is
  absent.
- Converts the six extracted GTK4 colors (`background`, `foreground`, `primary`,
  `success`, `warning`, `error`) into a tinted extended iced palette with
  Light/Dark fallback.
- Owns generic styles: window background, sidebar, content cards, status bar,
  dividers, navigation items, secondary/primary/danger buttons, text inputs,
  pick lists, muted text, and error/notice banners.

## Usage

```toml
[dependencies]
iced-gtk-theme = { git = "https://github.com/skea999/iced-headerbar", tag = "v0.4.3", package = "iced-gtk-theme" }
```

```rust
use iced_gtk_theme::{read_gtk4_appearance, theme_for_appearance};

let appearance = read_gtk4_appearance(&config_home);
let theme = theme_for_appearance(&appearance);

// container(body).style(iced_gtk_theme::content_card)
// text_input("", value).style(iced_gtk_theme::input_style)
```

Use `default-features = false` for the pure GTK4 reader and layout model with
no iced dependency.

GPL-3.0-or-later. See the repository `LICENSE` and `COPYRIGHT`.
