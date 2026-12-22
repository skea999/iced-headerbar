# iced-headerbar

Reusable client-side header bar and GTK4 appearance reader for
[iced](https://iced.rs) 0.14 applications.

The crate has two parts:

- **Pure GTK4 appearance reader** (always available, no iced dependency when
  built with `--no-default-features`): parses
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` and
  `gtk-4.0/gtk.css` using safe, bounded, no-follow Rust readers. No GTK
  bindings, no C libraries, no `unsafe`.
- **iced widget** (default `widget` feature): a generic `HeaderBar` builder
  with title, draggable area, and minimize/maximize/close controls, plus an
  `iced_theme` converter that maps the GTK4 palette into an iced `Theme`.

## GTK4 source of truth

`settings.ini` `[Settings]`:

- `gtk-decoration-layout` -> button order/visibility (`left:right`, tokens
  `minimize`, `maximize`, `close`; default right-side
  `minimize,maximize,close`)
- `gtk-application-prefer-dark-theme` -> light/dark fallback
- `gtk-theme-name`, `gtk-font-name` -> exposed on `Gtk4Appearance`

`gtk.css`:

- `@define-color` palette variables (`headerbar_*`, `window_*`, `theme_*`,
  `accent_bg_color`, `theme_selected_bg_color`, `success_color`,
  `warning_color`, `destructive_bg_color`, `error_bg_color`)
- complete palette -> custom iced `Theme`; otherwise present light config ->
  `Theme::Light`, dark or missing config -> `Theme::Dark`

## Usage

```toml
[dependencies]
iced-headerbar = { git = "https://github.com/skea999/iced-headerbar", tag = "v0.1.0" }
```

```rust
use iced_headerbar::{HeaderBar, read_gtk4_appearance};

let appearance = read_gtk4_appearance(&config_home);
let header = HeaderBar::new(title, window_id, appearance.buttons)
    .radius(8.0)
    .on_drag(DragWindow(window_id))
    .on_minimize(MinimizeWindow(window_id))
    .on_maximize(MaximizeWindow(window_id))
    .on_close(CloseWindow(window_id))
    .view();
```

For a pure reader without iced:

```toml
[dependencies]
iced-headerbar = { git = "https://github.com/skea999/iced-headerbar", tag = "v0.1.0", default-features = false }
```

## Validation

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo test --locked --no-default-features --all-targets
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo doc --locked --no-deps --all-features
```

## License

GPL-3.0-or-later. See `LICENSE`.
