# iced-headerbar

Workspace with two reusable crates for [iced](https://iced.rs) 0.14
applications:

- **`iced-gtk-theme`** (`crates/iced-gtk-theme`): pure GTK4 appearance reader
  plus the shared COSMIC/GNOME-style theme. It parses
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` and
  `gtk-4.0/gtk.css` using safe, bounded, no-follow Rust readers, builds the
  custom extended palette from the six GTK4 colors, and exposes generic styles
  for surfaces, cards, navigation, buttons, inputs, pick lists, banners, and
  status bars. Without the default `theme` feature it builds with no iced
  dependency and exposes only the pure reader and layout model.
- **`iced-headerbar`** (workspace root): COSMIC-style `HeaderBar` widget with a
  transparent 47 px surface rounded only at the top corners, a centered bold
  14 px title, full-bar drag area, and 32 px pill minimize/maximize/close
  controls. It depends on `iced-gtk-theme` and re-exports the GTK4 reader so
  existing `iced-headerbar` consumers keep the same API.

Both crates are `GPL-3.0-or-later`.

## Contents

- [GTK4 source of truth](#gtk4-source-of-truth)
- [Reader limits and fallbacks](#reader-limits-and-fallbacks)
- [Features](#features)
- [Usage](#usage)
- [Prerequisites and platform](#prerequisites-and-platform)
- [Validation](#validation)
- [Dependency and advisory policy](#dependency-and-advisory-policy)
- [License](#license)

## GTK4 source of truth

`settings.ini` `[Settings]` (UTF-8, optional BOM, `#`/`;` comments, quoted
values, duplicate keys last-wins; malformed or differently named sections end
`[Settings]`):

- `gtk-decoration-layout` -> button order/visibility (`left:right`; tokens
  `minimize`, `maximize`, `close`; unknown tokens ignored; duplicates keep the
  first occurrence across both sides; at most three buttons; a missing colon
  means all right; a syntactically valid layout with no supported buttons
  (for example `:` or `:menu`) keeps an explicit empty layout; invalid
  separators and empty values fall back to the default right-side
  `minimize,maximize,close`). Surrounding quotes/whitespace are trimmed.
- `gtk-application-prefer-dark-theme` -> light/dark fallback (`true`/`1`/`yes`/
  `on`, case-insensitive; invalid values mean false)
- `gtk-theme-name`, `gtk-font-name` -> raw non-empty strings exposed on
  `Gtk4Appearance`

`gtk.css` (plain top-level declarations and declarations inside `:root { ... }`
only; quoted strings, comments, selectors, `@media`, and `@supports` blocks do
not contribute declarations):

- `@import` of local same-directory CSS files (for example GTK4 wrapper CSS
  importing `dank-colors.css`) is resolved before parsing: `@import
  url("name.css");` and `@import "name.css";` are supported. Only simple
  filenames in `gtk-4.0/` are accepted; traversal, absolute paths, symlinks,
  non-regular files, oversized files, missing files, and unsupported media
  queries are ignored. Imports are bounded to 8 levels, 16 files, and 4 MiB
  total; imported definitions appear before the importing stylesheet.
- `@define-color` top-level palette variables. Priority per channel:
  - background: `headerbar_bg_color` > `window_bg_color` > `theme_bg_color`
  - foreground: `headerbar_fg_color` > `window_fg_color` > `theme_fg_color`
  - primary: `accent_bg_color` > `theme_selected_bg_color`
  - success: `success_color` > `success_bg_color`, else derived from `primary`
  - warning: `warning_color`, else derived as `mix(error, primary, 0.5)`
  - error: `destructive_bg_color` > `error_bg_color` > `error_color`
  A preferred name that is missing or resolves to an invalid color falls
  through to the next name in its group. Background, foreground, primary and
  error are required; when success/warning are missing the shared shell
  derivations keep DMS/Matugen palettes usable. Without the four required
  colors `colors` is `None`.
- Supported color expressions: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, CSS
  named colors, `transparent`, `rgb()`/`rgba()` with comma or space syntax
  (including `/ alpha`), `alpha(color, ratio)` (multiplies the existing alpha
  channel), `shade(color, factor)` (multiplies HSL lightness, clamped to
  0..1, preserving alpha), `mix(first, second, weight)`
  (linear RGBA interpolation), and `@name` references. References and nested
  functions are capped at depth 32 with cycle rejection. Results normalize to
  lowercase `#rrggbb` or `#rrggbbaa` (alpha retained when non-opaque).
  Unsupported CSS colors/functions resolve to invalid and trigger channel
  fallback.
- `color-scheme: dark|light` in top-level CSS or inside `:root { ... }`
  overrides `gtk-application-prefer-dark-theme`; property matching is
  ASCII-case-insensitive, declarations are last-wins, and `//` lines are
  ignored as text. Malformed or unsupported values do not override. When
  `color-scheme` is absent, the extracted background color selects dark mode
  when its luminance is below 50%, so a wrapper importing a partial shell
  palette still gets the right fallback.

A complete `gtk.css` palette produces the custom `gtk4` iced theme. Otherwise a
present GTK4 configuration with `dark == false` uses `Theme::Light`; missing or
dark configuration uses `Theme::Dark`.

## Reader limits and fallbacks

`read_gtk4_appearance(config_home)` is pure Rust and uses no GTK/C bindings:

- The caller resolves `${XDG_CONFIG_HOME:-$HOME/.config}` and passes it as
  `config_home`; the function does not read environment variables.
- `config_home` must be absolute and contain only normal components; relative
  paths, `.`/`..`, symlinks (at any component), non-UTF-8 path components on
  Unix are handled safely (non-UTF-8 components are traversed as bytes), and
  non-regular files are rejected.
- Each file (including each resolved CSS import) is read no-follow,
  nonblocking, and non-ctty, must be a regular file, and is capped at 1 MiB.
  Oversized files are rejected before reading their contents. CSS imports are
  bounded to 8 levels, 16 files, and 4 MiB total. Invalid UTF-8 is treated as
  absent.
- `present` is true when at least one valid file was read; an empty valid file
  still sets `present = true`. Invalid paths, symlinks, FIFOs, directories,
  oversized files, and read errors fall back per file to defaults or `None`.
- Call the reader on startup/config refresh and cache the returned
  `Gtk4Appearance` in application state; do not call it per frame.

## Features

| Feature | Default | Effect |
|---------|---------|--------|
| `iced-headerbar` `widget` | yes | Enables `HeaderBar`, `iced_theme`, `parse_color`, `header_bar_style`, `header_button_style`, and optional `iced` 0.14 with minimal `wayland` + `thread-pool` + `tiny-skia` features. Requires `iced-gtk-theme/theme`. |
| `iced-headerbar` none | no | `--no-default-features` builds only the re-exported pure GTK4 reader and layout model with no `iced` dependency. |
| `iced-gtk-theme` `theme` | yes | Enables the extended iced palette and generic style helpers; optional `iced` 0.14 with the same minimal feature set. |
| `iced-gtk-theme` none | no | `--no-default-features` builds only the pure GTK4 reader, color parser, layout parser, and `Gtk4Colors` with no `iced` dependency. |

## Usage

For another iced app that only needs the theme:

```toml
[dependencies]
iced-gtk-theme = { git = "https://github.com/skea999/iced-headerbar", tag = "v0.4.3", package = "iced-gtk-theme" }
```

```rust
use iced_gtk_theme::{read_gtk4_appearance, theme_for_appearance};

let appearance = read_gtk4_appearance(&config_home);
let theme = theme_for_appearance(&appearance);

// Widgets use the same crate-owned styles:
// container(body).style(iced_gtk_theme::content_card)
// text_input("", value).style(iced_gtk_theme::input_style)
```

The crate owns all palette math, surface tokens, radii, and widget styles;
consumers only choose layout and which semantic style to apply.

For the header bar crate:

```toml
[dependencies]
iced-headerbar = { git = "https://github.com/skea999/iced-headerbar", tag = "v0.4.3" }
```

```rust
use iced_headerbar::{HeaderBar, iced_theme, read_gtk4_appearance};

let appearance = read_gtk4_appearance(&config_home);
let theme = iced_theme(&appearance);
let header = HeaderBar::new(title, window_id, appearance.buttons.clone())
    .radius(12.0) // default top corner radius is 12.0 logical pixels
    .maximized(is_maximized)
    .minimize_tooltip("Minimize")
    .maximize_tooltip("Maximize")
    .restore_tooltip("Restore")
    .close_tooltip("Close")
    .on_drag(DragWindow(window_id))
    .on_minimize(MinimizeWindow(window_id))
    .on_maximize(MaximizeWindow(window_id))
    .on_close(CloseWindow(window_id))
    .view();
```

Callbacks accept either a direct `Message` value or a
`FnOnce(window::Id) -> Message` factory; factories receive the header bar's
window id. Controls without a matching callback are omitted. The surface is
transparent with a top-only corner radius; the consuming window must be
transparent and paint the window body background (with matching top corners)
for the rounded corners to show. Controls are 32 px pills with a radius of
16 px; the title is centered between equal-width left/right control slots,
never wraps, and is clipped to the available title width. The full bar outside
the controls is draggable; control buttons capture their own presses. With
`maximized(true)`, the maximize control shows the restore glyph and uses the
restore tooltip. Optional tooltip text is shown on hover, and a double click
on the bar emits the maximize callback when one is configured.

For a pure reader without iced:

```toml
[dependencies]
iced-headerbar = { git = "https://github.com/skea999/iced-headerbar", tag = "v0.4.3", default-features = false }
```

## Prerequisites and platform

- Rust 1.89 or newer, edition 2024 (pinned in `rust-toolchain.toml`).
- Unix/Linux target; the reader uses `rustix` file APIs and the widget defaults
  to Wayland through iced's minimal feature set. CI uses Debian bookworm
  (`rust:1.89-bookworm` pinned by digest) and installs the native Wayland/X11/
  Vulkan/font development packages needed to compile iced's dependencies.
- For local validation in a container, keep the checkout read-only and mount
  only a writable artifacts directory; mounting the project read-only with a
  writable `artifacts/` directory matches CI.

## Validation

Run in a Linux container with native dependencies installed:

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo test --locked --no-default-features --all-targets
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features
cargo deny check advisories bans licenses sources
```

## Dependency and advisory policy

`deny.toml` enforces the license allowlist, wildcard bans, crates.io-only
sources, and advisory review. The current pinned iced dependency graph carries
one reviewed unmaintained-advisory exception (`RUSTSEC-2026-0192`,
`ttf-parser`; no patched upstream release yet; review by 2027-06-15). CI runs
the deny check alongside format, tests, clippy, and docs. Dependency updates
must keep `Cargo.lock` committed and pass the deny gate.

## License

GPL-3.0-or-later. See `LICENSE` and `COPYRIGHT`.

Copyright (C) 2026 skea999.
