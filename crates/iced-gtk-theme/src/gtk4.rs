// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! Pure Rust GTK4 appearance reader.
//!
//! Reads `${config_home}/gtk-4.0/settings.ini` and
//! `${config_home}/gtk-4.0/gtk.css` with bounded, no-follow, nonblocking
//! regular-file reads. No GTK or C bindings are used.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path};

use rustix::fs::{FileType, Mode, OFlags, fstat, open, openat};
use rustix::io::Errno;

use crate::color::{Rgba, named_color, parse_hex};
use crate::layout::WindowButtonLayout;

/// Maximum bytes accepted from each GTK4 configuration file.
const MAX_CONFIG_BYTES: usize = 1024 * 1024;
/// Maximum nesting depth for local CSS `@import` files.
const MAX_IMPORT_DEPTH: usize = 8;
/// Maximum number of local CSS files imported from `gtk.css`.
const MAX_IMPORT_FILES: usize = 16;
/// Maximum bytes accepted across `gtk.css` and all imported CSS files.
const MAX_IMPORT_BYTES: usize = 4 * MAX_CONFIG_BYTES;

/// Resolution depth cap for color references and nested color functions.
const MAX_COLOR_REF_DEPTH: usize = 32;

const SETTINGS_DIR: &str = "gtk-4.0";
const SETTINGS_FILE: &str = "settings.ini";
const CSS_FILE: &str = "gtk.css";

/// Six-color palette extracted from GTK4 `@define-color` variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gtk4Colors {
    /// Normalized background color from `headerbar_bg_color`, `window_bg_color`,
    /// or `theme_bg_color`.
    pub background: String,
    /// Normalized foreground color from `headerbar_fg_color`,
    /// `window_fg_color`, or `theme_fg_color`.
    pub foreground: String,
    /// Normalized primary color from `accent_bg_color` or
    /// `theme_selected_bg_color`.
    pub primary: String,
    /// Normalized success color from `success_color`.
    pub success: String,
    /// Normalized warning color from `warning_color`.
    pub warning: String,
    /// Normalized error color from `destructive_bg_color`, `error_bg_color`,
    /// or `error_color`.
    pub error: String,
}

/// GTK4 appearance state read from `settings.ini` and `gtk.css`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gtk4Appearance {
    /// Whether at least one GTK4 configuration file was read successfully.
    pub present: bool,
    /// Whether dark mode is selected. `gtk.css` `color-scheme` overrides
    /// `gtk-application-prefer-dark-theme` when present.
    pub dark: bool,
    /// Complete six-color palette from `gtk.css`, when all entries resolve.
    pub colors: Option<Gtk4Colors>,
    /// Window button layout from `gtk-decoration-layout`.
    pub buttons: WindowButtonLayout,
    /// Raw `gtk-theme-name` value, when present and non-empty.
    pub theme_name: Option<String>,
    /// Raw `gtk-font-name` value, when present and non-empty.
    pub font_name: Option<String>,
}

/// Read GTK4 appearance under `config_home`.
///
/// The caller resolves `${XDG_CONFIG_HOME:-$HOME/.config}` and passes it as
/// `config_home`; relative paths, `.`/`..` components, symlinks, non-regular
/// files, oversized files, and read errors fall back to defaults or `None`.
/// An empty valid file still counts as present. Cache the returned value in
/// the application state instead of calling this per frame.
#[must_use]
pub fn read_gtk4_appearance(config_home: &Path) -> Gtk4Appearance {
    let (settings_text, css_text) = read_gtk4_files(config_home);
    let present = settings_text.is_some() || css_text.is_some();
    let settings = settings_text
        .as_deref()
        .map(parse_settings_ini)
        .unwrap_or_default();
    let (css_dark, colors) = css_text
        .as_deref()
        .map(parse_gtk_css)
        .unwrap_or((None, None));

    Gtk4Appearance {
        present,
        dark: css_dark.unwrap_or(settings.prefer_dark),
        colors,
        buttons: settings.layout.unwrap_or_default(),
        theme_name: settings.theme_name,
        font_name: settings.font_name,
    }
}

fn read_gtk4_files(config_home: &Path) -> (Option<String>, Option<String>) {
    let Some(root) = open_config_root(config_home) else {
        return (None, None);
    };
    let Ok(dir) = openat(
        &root,
        SETTINGS_DIR,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) else {
        return (None, None);
    };
    let settings = read_text_file(&dir, SETTINGS_FILE);
    let css = read_text_file(&dir, CSS_FILE).map(|css| {
        let mut stack = vec![CSS_FILE.to_owned()];
        let mut imports = 0_usize;
        let mut total = css.len();
        expand_css_imports(&dir, &css, 0, &mut stack, &mut imports, &mut total)
    });
    (settings, css)
}

fn read_text_file(dir: &OwnedFd, file_name: &str) -> Option<String> {
    let file = openat(
        dir,
        file_name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    let stat = fstat(&file).ok()?;
    if !matches!(FileType::from_raw_mode(stat.st_mode), FileType::RegularFile) {
        return None;
    }
    if stat.st_size > MAX_CONFIG_BYTES as i64 {
        return None;
    }
    let mut bytes = Vec::with_capacity(stat.st_size.max(0) as usize);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        match rustix::io::read(&file, &mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                if bytes.len().saturating_add(count) > MAX_CONFIG_BYTES {
                    return None;
                }
                bytes.extend_from_slice(&buffer[..count]);
            }
            Err(Errno::INTR) => continue,
            Err(_) => return None,
        }
    }
    String::from_utf8(bytes).ok()
}

/// Resolve local top-level CSS `@import` files inside the `gtk-4.0`
/// directory and prepend their cleaned contents before the importing sheet.
/// Imports are optional: unsupported, missing, or unsafe targets are skipped
/// so a shell-owned wrapper can import its palette while still leaving the
/// rest of the stylesheet readable.
fn expand_css_imports(
    dir: &OwnedFd,
    css: &str,
    depth: usize,
    stack: &mut Vec<String>,
    imports: &mut usize,
    total: &mut usize,
) -> String {
    if depth >= MAX_IMPORT_DEPTH {
        return css.to_owned();
    }
    let cleaned = strip_css_comments(css);
    let bytes = cleaned.as_bytes();
    let mut imported = String::new();
    let mut index = 0;
    let mut quote: Option<u8> = None;
    let mut brace_depth = 0_usize;
    while index < bytes.len() {
        if consume_quoted(bytes, &mut index, &mut quote) {
            continue;
        }
        match bytes[index] {
            b'"' | b'\'' => {
                quote = Some(bytes[index]);
                index += 1;
            }
            b'{' => {
                brace_depth += 1;
                index += 1;
            }
            b'}' => {
                brace_depth = brace_depth.saturating_sub(1);
                index += 1;
            }
            b'@' if brace_depth == 0 => {
                if let Some((end, statement)) = css_import_statement(&cleaned, index) {
                    if let Some(name) = parse_css_import_name(statement)
                        && let Some(text) =
                            read_css_import(dir, &name, depth + 1, stack, imports, total)
                    {
                        imported.push_str(&text);
                        if !imported.ends_with('\n') {
                            imported.push('\n');
                        }
                    }
                    index = end;
                } else {
                    index += 1;
                }
            }
            _ => index += 1,
        }
    }
    if imported.is_empty() {
        cleaned.into_owned()
    } else {
        let mut combined = imported;
        combined.push_str(&cleaned);
        combined
    }
}

fn read_css_import(
    dir: &OwnedFd,
    name: &str,
    depth: usize,
    stack: &mut Vec<String>,
    imports: &mut usize,
    total: &mut usize,
) -> Option<String> {
    if depth >= MAX_IMPORT_DEPTH
        || *imports >= MAX_IMPORT_FILES
        || stack.iter().any(|item| item == name)
    {
        return None;
    }
    let text = read_text_file(dir, name)?;
    if total.saturating_add(text.len()) > MAX_IMPORT_BYTES {
        return None;
    }
    *imports += 1;
    *total += text.len();
    stack.push(name.to_owned());
    let expanded = expand_css_imports(dir, &text, depth, stack, imports, total);
    stack.pop();
    Some(expanded)
}

fn css_import_statement(css: &str, start: usize) -> Option<(usize, &str)> {
    let rest = css.get(start..)?;
    let prefix = rest.get(..7)?;
    if !prefix.eq_ignore_ascii_case("@import") {
        return None;
    }
    if rest
        .as_bytes()
        .get(7)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }
    let bytes = css.as_bytes();
    let mut index = start + 7;
    let mut quote: Option<u8> = None;
    let mut paren_depth = 0_usize;
    while index < bytes.len() {
        if consume_quoted(bytes, &mut index, &mut quote) {
            continue;
        }
        match bytes[index] {
            b'"' | b'\'' => {
                quote = Some(bytes[index]);
                index += 1;
            }
            b'(' => {
                paren_depth += 1;
                index += 1;
            }
            b')' => {
                paren_depth = paren_depth.saturating_sub(1);
                index += 1;
            }
            b';' if paren_depth == 0 => {
                return css
                    .get(start + 7..index)
                    .map(|statement| (index + 1, statement));
            }
            b'{' | b'}' if paren_depth == 0 => return None,
            _ => index += 1,
        }
    }
    None
}

fn parse_css_import_name(statement: &str) -> Option<String> {
    let statement = statement.trim();
    let (name, rest) = if statement
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("url("))
    {
        let after = statement.get(4..)?;
        let close = after.find(')')?;
        let inner = after.get(..close)?.trim();
        let rest = after.get(close + 1..)?.trim();
        (strip_css_quotes(inner)?.to_owned(), rest)
    } else {
        let quote = statement
            .chars()
            .next()
            .filter(|ch| matches!(ch, '"' | '\''));
        let quote = quote?;
        let after = statement.get(1..)?;
        let close = after.find(quote)?;
        let inner = after.get(..close)?;
        let rest = after.get(close + 1..)?.trim();
        (inner.to_owned(), rest)
    };
    if !rest.is_empty() || !valid_css_import_name(&name) {
        return None;
    }
    Some(name)
}

fn strip_css_quotes(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        let double = bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"');
        let single = bytes.first() == Some(&b'\'') && bytes.last() == Some(&b'\'');
        if double || single {
            return trimmed.get(1..trimmed.len() - 1).map(str::trim);
        }
    }
    Some(trimmed)
}

fn valid_css_import_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes != b"."
        && bytes != b".."
        && !bytes.contains(&b'/')
        && !bytes.contains(&0)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

fn open_config_root(config_home: &Path) -> Option<OwnedFd> {
    if !config_home.is_absolute() {
        return None;
    }
    let mut names = Vec::new();
    for component in config_home.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                if !valid_component(name) {
                    return None;
                }
                names.push(name);
            }
            _ => return None,
        }
    }
    let mut dir = open(
        "/",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    for name in names {
        dir = openat(
            &dir,
            name,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
    }
    Some(dir)
}

fn valid_component(name: &OsStr) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes != b"."
        && bytes != b".."
        && !bytes.contains(&b'/')
        && !bytes.contains(&0)
}

#[derive(Default)]
struct ParsedSettings {
    layout: Option<WindowButtonLayout>,
    prefer_dark: bool,
    theme_name: Option<String>,
    font_name: Option<String>,
}

fn parse_settings_ini(contents: &str) -> ParsedSettings {
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(contents);
    let mut parsed = ParsedSettings::default();
    let mut in_settings = false;
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            in_settings = line.len() >= 2
                && line.ends_with(']')
                && line[1..line.len() - 1].trim() == "Settings";
            continue;
        }
        if !in_settings {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = clean_ini_value(value);
        match key {
            "gtk-decoration-layout" => {
                parsed.layout = WindowButtonLayout::parse(value);
            }
            "gtk-application-prefer-dark-theme" => {
                parsed.prefer_dark = parse_bool(value).unwrap_or(false);
            }
            "gtk-theme-name" => {
                parsed.theme_name = non_empty(value);
            }
            "gtk-font-name" => {
                parsed.font_name = non_empty(value);
            }
            _ => {}
        }
    }
    parsed
}

fn clean_ini_value(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        let double = bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"');
        let single = bytes.first() == Some(&b'\'') && bytes.last() == Some(&b'\'');
        if double || single {
            return trimmed[1..trimmed.len() - 1].trim();
        }
    }
    trimmed
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_gtk_css(css: &str) -> (Option<bool>, Option<Gtk4Colors>) {
    let cleaned = strip_css_comments(css);
    let mut definitions: BTreeMap<&str, &str> = BTreeMap::new();
    let mut color_scheme = None;
    visit_css_declarations(&cleaned, |statement, in_root| {
        if !in_root && let Some((name, value)) = parse_define_color(statement) {
            definitions.insert(name, value);
        }
        if let Some(dark) = parse_color_scheme(statement) {
            color_scheme = Some(dark);
        }
    });
    let colors = build_colors(&definitions);
    let inferred = inferred_dark(&definitions);
    (color_scheme.or(inferred), colors)
}

/// Infer dark mode from the palette background when `color-scheme` is absent.
/// Shell wrappers often only `@import` a palette whose supporting colors are
/// incomplete, so the background still has to select the dark fallback.
fn inferred_dark(definitions: &BTreeMap<&str, &str>) -> Option<bool> {
    let background = first_color(
        definitions,
        &["headerbar_bg_color", "window_bg_color", "theme_bg_color"],
    )?;
    let rgba = parse_hex(&background)?;
    let luminance = 0.2126 * f64::from(rgba.red)
        + 0.7152 * f64::from(rgba.green)
        + 0.0722 * f64::from(rgba.blue);
    Some(luminance < 127.5)
}

fn consume_quoted(bytes: &[u8], index: &mut usize, quote: &mut Option<u8>) -> bool {
    let Some(delimiter) = *quote else {
        return false;
    };
    match bytes.get(*index) {
        Some(b'\\') => *index = (*index + 2).min(bytes.len()),
        Some(byte) if *byte == delimiter => {
            *quote = None;
            *index += 1;
        }
        _ => *index += 1,
    }
    true
}

fn strip_css_comments(input: &str) -> Cow<'_, str> {
    let bytes = input.as_bytes();
    let mut output: Option<String> = None;
    let mut copied_until = 0;
    let mut quote: Option<u8> = None;
    let mut index = 0;
    while index < bytes.len() {
        if consume_quoted(bytes, &mut index, &mut quote) {
            continue;
        }
        let byte = bytes[index];
        match byte {
            b'"' | b'\'' => {
                quote = Some(byte);
                index += 1;
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                let start = index;
                index += 2;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                index = (index + 2).min(bytes.len());
                let out = output.get_or_insert_with(|| String::with_capacity(input.len()));
                out.push_str(&input[copied_until..start]);
                out.push(' ');
                copied_until = index;
            }
            _ => index += 1,
        }
    }
    match output {
        None => Cow::Borrowed(input),
        Some(mut out) => {
            out.push_str(&input[copied_until..]);
            Cow::Owned(out)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CssBlock {
    Top,
    Root,
    Ignored,
}

fn visit_css_declarations<'a>(css: &'a str, mut visit: impl FnMut(&'a str, bool)) {
    let bytes = css.as_bytes();
    let mut index = 0;
    let mut statement_start: Option<usize> = None;
    let mut quote: Option<u8> = None;
    let mut paren_depth = 0_usize;
    let mut brace_depth = 0_usize;
    let mut block = CssBlock::Top;
    while index < bytes.len() {
        if consume_quoted(bytes, &mut index, &mut quote) {
            continue;
        }
        let byte = bytes[index];
        match byte {
            b'/' if statement_start.is_none()
                && in_declaration_context(block, brace_depth)
                && bytes.get(index + 1) == Some(&b'/') =>
            {
                index += 2;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'"' | b'\'' => {
                if in_declaration_context(block, brace_depth) && statement_start.is_none() {
                    statement_start = Some(index);
                }
                quote = Some(byte);
                index += 1;
            }
            b'(' => {
                if in_declaration_context(block, brace_depth) && statement_start.is_none() {
                    statement_start = Some(index);
                }
                paren_depth += 1;
                index += 1;
            }
            b')' => {
                paren_depth = paren_depth.saturating_sub(1);
                index += 1;
            }
            b'{' => {
                if brace_depth == 0 {
                    let prelude = statement_start
                        .map(|start| css[start..index].trim())
                        .unwrap_or("");
                    block = if prelude.eq_ignore_ascii_case(":root") {
                        CssBlock::Root
                    } else {
                        CssBlock::Ignored
                    };
                    brace_depth = 1;
                } else {
                    brace_depth += 1;
                }
                statement_start = None;
                paren_depth = 0;
                index += 1;
            }
            b'}' => {
                if brace_depth > 0 {
                    if brace_depth == 1 {
                        if block == CssBlock::Root {
                            flush_statement(css, &mut statement_start, index, true, &mut visit);
                        }
                        block = CssBlock::Top;
                    }
                    brace_depth -= 1;
                }
                statement_start = None;
                paren_depth = 0;
                index += 1;
            }
            b';' if paren_depth == 0
                && (brace_depth == 0 || (block == CssBlock::Root && brace_depth == 1)) =>
            {
                flush_statement(
                    css,
                    &mut statement_start,
                    index,
                    block == CssBlock::Root,
                    &mut visit,
                );
                index += 1;
            }
            _ => {
                if in_declaration_context(block, brace_depth)
                    && statement_start.is_none()
                    && !byte.is_ascii_whitespace()
                {
                    statement_start = Some(index);
                }
                index += 1;
            }
        }
    }
    if matches!(block, CssBlock::Top) || (block == CssBlock::Root && brace_depth == 1) {
        flush_statement(
            css,
            &mut statement_start,
            bytes.len(),
            block == CssBlock::Root,
            &mut visit,
        );
    }
}

fn in_declaration_context(block: CssBlock, brace_depth: usize) -> bool {
    (block == CssBlock::Top && brace_depth == 0) || (block == CssBlock::Root && brace_depth == 1)
}

fn flush_statement<'a>(
    css: &'a str,
    statement_start: &mut Option<usize>,
    end: usize,
    in_root: bool,
    visit: &mut impl FnMut(&'a str, bool),
) {
    if let Some(start) = statement_start.take() {
        let statement = css[start..end].trim();
        if !statement.is_empty() {
            visit(statement, in_root);
        }
    }
}

fn parse_define_color(statement: &str) -> Option<(&str, &str)> {
    let rest = statement.strip_prefix("@define-color")?;
    if !rest.chars().next()?.is_whitespace() {
        return None;
    }
    let rest = rest.trim_start();
    let (name, value) = rest.split_once(char::is_whitespace)?;
    let name = name.trim();
    if name.is_empty() || !name.bytes().all(valid_color_ident) {
        return None;
    }
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Some((name, value))
}

fn valid_color_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

fn parse_color_scheme(statement: &str) -> Option<bool> {
    let (property, value) = statement.split_once(':')?;
    if !property.trim().eq_ignore_ascii_case("color-scheme") {
        return None;
    }
    let token = value
        .trim()
        .split(|ch: char| ch.is_whitespace() || matches!(ch, '}' | '{' | ';'))
        .next()
        .unwrap_or_default();
    if token.eq_ignore_ascii_case("dark") {
        Some(true)
    } else if token.eq_ignore_ascii_case("light") {
        Some(false)
    } else {
        None
    }
}

fn build_colors(definitions: &BTreeMap<&str, &str>) -> Option<Gtk4Colors> {
    let background = first_color(
        definitions,
        &["headerbar_bg_color", "window_bg_color", "theme_bg_color"],
    )?;
    let foreground = first_color(
        definitions,
        &["headerbar_fg_color", "window_fg_color", "theme_fg_color"],
    )?;
    let primary = first_color(definitions, &["accent_bg_color", "theme_selected_bg_color"])?;
    let error = first_color(
        definitions,
        &["destructive_bg_color", "error_bg_color", "error_color"],
    )?;
    // DMS/Matugen palettes omit success/warning; derive them the same way the
    // shell snapshot does (success = primary, warning = half error/primary).
    let success = first_color(definitions, &["success_color", "success_bg_color"])
        .unwrap_or_else(|| primary.clone());
    let warning = first_color(definitions, &["warning_color"])
        .unwrap_or_else(|| mix_hex(&error, &primary, 0.5).unwrap_or_else(|| error.clone()));
    Some(Gtk4Colors {
        background,
        foreground,
        primary,
        success,
        warning,
        error,
    })
}

fn mix_hex(first: &str, second: &str, weight: f32) -> Option<String> {
    let first = parse_hex(first)?;
    let second = parse_hex(second)?;
    let mix = |left: u8, right: u8| -> u8 {
        (f32::from(left).mul_add(1.0 - weight, f32::from(right) * weight))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Some(
        Rgba {
            red: mix(first.red, second.red),
            green: mix(first.green, second.green),
            blue: mix(first.blue, second.blue),
            alpha: mix(first.alpha, second.alpha),
        }
        .to_hex(),
    )
}

fn first_color(definitions: &BTreeMap<&str, &str>, names: &[&str]) -> Option<String> {
    for name in names {
        let mut stack = Vec::new();
        if let Some(color) = resolve_color(name, definitions, &mut stack, 0) {
            return Some(color);
        }
    }
    None
}

fn resolve_color(
    name: &str,
    definitions: &BTreeMap<&str, &str>,
    stack: &mut Vec<String>,
    depth: usize,
) -> Option<String> {
    if depth >= MAX_COLOR_REF_DEPTH || stack.iter().any(|item| item == name) {
        return None;
    }
    let raw = definitions.get(name)?.trim();
    if let Some(reference) = raw.strip_prefix('@') {
        let reference = reference.trim();
        if reference.is_empty() || !reference.bytes().all(valid_color_ident) {
            return None;
        }
        stack.push(name.to_owned());
        let resolved = resolve_color(reference, definitions, stack, depth + 1);
        stack.pop();
        return resolved;
    }
    parse_color_expression(raw, definitions, stack, depth).map(Rgba::to_hex)
}

fn parse_color_expression(
    raw: &str,
    definitions: &BTreeMap<&str, &str>,
    stack: &mut Vec<String>,
    depth: usize,
) -> Option<Rgba> {
    if depth >= MAX_COLOR_REF_DEPTH {
        return None;
    }
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if let Some(reference) = value.strip_prefix('@') {
        let reference = reference.trim();
        if reference.is_empty() || !reference.bytes().all(valid_color_ident) {
            return None;
        }
        return resolve_rgba(reference, definitions, stack, depth + 1);
    }
    if value.starts_with('#') {
        return parse_hex(value);
    }
    if value.eq_ignore_ascii_case("transparent") {
        return Some(Rgba {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 0,
        });
    }
    if let Some((name, inner)) = split_function(value) {
        if name.eq_ignore_ascii_case("rgb") {
            return parse_rgb_call(false, inner);
        }
        if name.eq_ignore_ascii_case("rgba") {
            return parse_rgb_call(true, inner);
        }
        if name.eq_ignore_ascii_case("alpha") {
            let args = split_args(inner, 2)?;
            if args.len() != 2 {
                return None;
            }
            let color = parse_color_expression(args[0], definitions, stack, depth + 1)?;
            let ratio = parse_alpha_u8(args[1])?;
            let alpha = (f32::from(color.alpha) * f32::from(ratio) / 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            return Some(Rgba { alpha, ..color });
        }
        if name.eq_ignore_ascii_case("shade") {
            let args = split_args(inner, 2)?;
            if args.len() != 2 {
                return None;
            }
            let color = parse_color_expression(args[0], definitions, stack, depth + 1)?;
            let factor = parse_shade_factor(args[1])?;
            let (red, green, blue) = shade_rgb(color.red, color.green, color.blue, factor);
            return Some(Rgba {
                red,
                green,
                blue,
                alpha: color.alpha,
            });
        }
        if name.eq_ignore_ascii_case("mix") {
            let args = split_args(inner, 3)?;
            if args.len() != 3 {
                return None;
            }
            let first = parse_color_expression(args[0], definitions, stack, depth + 1)?;
            let second = parse_color_expression(args[1], definitions, stack, depth + 1)?;
            let weight = parse_unit_interval(args[2])?;
            return Some(Rgba {
                red: mix_channel(first.red, second.red, weight),
                green: mix_channel(first.green, second.green, weight),
                blue: mix_channel(first.blue, second.blue, weight),
                alpha: mix_channel(first.alpha, second.alpha, weight),
            });
        }
        return None;
    }
    named_color(value)
}

fn resolve_rgba(
    name: &str,
    definitions: &BTreeMap<&str, &str>,
    stack: &mut Vec<String>,
    depth: usize,
) -> Option<Rgba> {
    if depth >= MAX_COLOR_REF_DEPTH || stack.iter().any(|item| item == name) {
        return None;
    }
    let raw = definitions.get(name)?.trim();
    stack.push(name.to_owned());
    let resolved = parse_color_expression(raw, definitions, stack, depth);
    stack.pop();
    resolved
}

fn split_function(value: &str) -> Option<(&str, &str)> {
    let open = value.find('(')?;
    let name = value[..open].trim();
    if name.is_empty() {
        return None;
    }
    let inner = value[open + 1..].strip_suffix(')')?.trim();
    Some((name, inner))
}

fn split_args(inner: &str, limit: usize) -> Option<Vec<&str>> {
    let mut args = Vec::with_capacity(limit);
    let mut start = 0;
    let mut depth = 0_usize;
    for (index, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                if args.len() >= limit {
                    return None;
                }
                args.push(inner[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 || args.len() >= limit {
        return None;
    }
    args.push(inner[start..].trim());
    Some(args)
}

fn parse_rgb_call(is_rgba: bool, inner: &str) -> Option<Rgba> {
    let inner = inner.trim();
    if inner.contains(',') {
        if inner.contains('/') {
            return None;
        }
        let args = split_args(inner, 4)?;
        let expected = if is_rgba { 4 } else { 3 };
        if args.len() != expected {
            return None;
        }
        return Some(Rgba {
            red: parse_channel(args[0])?,
            green: parse_channel(args[1])?,
            blue: parse_channel(args[2])?,
            alpha: if is_rgba {
                parse_alpha_u8(args[3])?
            } else {
                u8::MAX
            },
        });
    }
    let (channels, alpha_text) = match inner.split_once('/') {
        Some((channels, alpha)) => {
            if alpha.contains('/') {
                return None;
            }
            (channels.trim(), Some(alpha.trim()))
        }
        None => (inner, None),
    };
    let mut tokens = channels.split_whitespace();
    let red = parse_channel(tokens.next()?)?;
    let green = parse_channel(tokens.next()?)?;
    let blue = parse_channel(tokens.next()?)?;
    if tokens.next().is_some() {
        return None;
    }
    let alpha = match alpha_text {
        Some(text) => parse_alpha_u8(text)?,
        None if is_rgba => return None,
        None => u8::MAX,
    };
    Some(Rgba {
        red,
        green,
        blue,
        alpha,
    })
}

fn parse_percent(text: &str) -> Option<f32> {
    let percent = text.trim().strip_suffix('%')?;
    let value = percent.trim().parse::<f32>().ok()?;
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return None;
    }
    Some(value / 100.0)
}

fn parse_channel(text: &str) -> Option<u8> {
    let text = text.trim();
    if let Some(ratio) = parse_percent(text) {
        return Some((ratio * 255.0).round() as u8);
    }
    let value = text.parse::<f32>().ok()?;
    if !value.is_finite() || !(0.0..=255.0).contains(&value) {
        return None;
    }
    Some(value.round() as u8)
}

fn parse_alpha_u8(text: &str) -> Option<u8> {
    let value = parse_unit_interval(text)?;
    Some((value * 255.0).round() as u8)
}

fn parse_unit_interval(text: &str) -> Option<f32> {
    let text = text.trim();
    if let Some(ratio) = parse_percent(text) {
        return Some(ratio);
    }
    let value = text.parse::<f32>().ok()?;
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return None;
    }
    Some(value)
}

fn parse_shade_factor(text: &str) -> Option<f32> {
    let value = text.trim().parse::<f32>().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some(value)
}

/// Apply GTK's `shade(color, factor)`: multiply the HSL lightness by `factor`
/// and convert back to sRGB, preserving alpha separately.
fn shade_rgb(red: u8, green: u8, blue: u8, factor: f32) -> (u8, u8, u8) {
    let r = f32::from(red) / 255.0;
    let g = f32::from(green) / 255.0;
    let b = f32::from(blue) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    let (hue, saturation) = if delta <= f32::EPSILON {
        (0.0, 0.0)
    } else {
        let saturation = if lightness > 0.5 {
            delta / (2.0 - max - min)
        } else {
            delta / (max + min)
        };
        let hue = if max == r {
            ((g - b) / delta + if g < b { 6.0 } else { 0.0 }) / 6.0
        } else if max == g {
            ((b - r) / delta + 2.0) / 6.0
        } else {
            ((r - g) / delta + 4.0) / 6.0
        };
        (hue, saturation)
    };
    let lightness = (lightness * factor).clamp(0.0, 1.0);
    let m2 = if lightness <= 0.5 {
        lightness * (1.0 + saturation)
    } else {
        lightness + saturation - lightness * saturation
    };
    let m1 = 2.0 * lightness - m2;
    let channel = |hue: f32| {
        let hue = hue.rem_euclid(1.0);
        let value = if hue < 1.0 / 6.0 {
            m1 + (m2 - m1) * hue * 6.0
        } else if hue < 0.5 {
            m2
        } else if hue < 2.0 / 3.0 {
            m1 + (m2 - m1) * (2.0 / 3.0 - hue) * 6.0
        } else {
            m1
        };
        (value * 255.0).round().clamp(0.0, 255.0) as u8
    };
    (
        channel(hue + 1.0 / 3.0),
        channel(hue),
        channel(hue - 1.0 / 3.0),
    )
}

fn mix_channel(first: u8, second: u8, weight: f32) -> u8 {
    (f32::from(first) * (1.0 - weight) + f32::from(second) * weight)
        .round()
        .clamp(0.0, 255.0) as u8
}
