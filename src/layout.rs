// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! Window button layout tokens shared with GTK decoration configuration.

/// One standard titlebar/window button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowButton {
    /// Minimize the window.
    Minimize,
    /// Toggle maximize/restore.
    Maximize,
    /// Close the window.
    Close,
}

/// Parsed `gtk-decoration-layout` (standard GNOME/GTK/XDG layout syntax).
///
/// Parsed layouts contain at most three unique buttons across both sides.
/// Manually constructed layouts may have larger vectors; call
/// [`WindowButtonLayout::normalized`] (or use [`crate::HeaderBar`], which
/// normalizes automatically) to enforce the same bounded invariant. Fields are
/// public for compatibility; prefer [`WindowButtonLayout::parse`] for config
/// input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowButtonLayout {
    /// Buttons shown on the left of the title, in visual order.
    pub left: Vec<WindowButton>,
    /// Buttons shown on the right of the title, in visual order.
    pub right: Vec<WindowButton>,
}

impl Default for WindowButtonLayout {
    fn default() -> Self {
        Self {
            left: Vec::new(),
            right: vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ],
        }
    }
}

impl WindowButtonLayout {
    /// Parse a standard `left:right` decoration layout string.
    ///
    /// A missing colon places every button on the right. Surrounding
    /// whitespace and quotes are trimmed. Unknown tokens (for example `menu`
    /// or `icon`) are ignored. Each recognized button appears at most once
    /// across both sides, keeping its first occurrence, so the result holds at
    /// most three buttons. Returns `None` only when the value is empty after
    /// trimming or the separator is invalid (multiple colons). A syntactically
    /// valid layout with no supported buttons (for example `:` or `:menu`)
    /// returns an empty layout, so GTK's explicit "no buttons" choice is
    /// preserved instead of falling back to the default controls.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim().trim_matches('"');
        if trimmed.trim().is_empty() {
            return None;
        }
        let (left_text, right_text) = match trimmed.split_once(':') {
            Some((left, right)) => {
                if left.contains(':') || right.contains(':') {
                    return None;
                }
                (left, right)
            }
            None => ("", trimmed),
        };
        let mut seen = [false; 3];
        let left = parse_layout_buttons(left_text, &mut seen);
        let right = if seen.iter().all(|seen| *seen) {
            Vec::new()
        } else {
            parse_layout_buttons(right_text, &mut seen)
        };
        Some(Self { left, right })
    }

    /// Whether a button appears on either side.
    #[must_use]
    pub fn contains(&self, button: WindowButton) -> bool {
        self.left.contains(&button) || self.right.contains(&button)
    }

    /// Return a layout with duplicates removed and at most three buttons.
    ///
    /// The first occurrence of each button wins across left then right; order
    /// within each side is preserved.
    #[must_use]
    pub fn normalized(&self) -> Self {
        let mut seen = [false; 3];
        let mut left = Vec::new();
        let mut right = Vec::new();
        for button in &self.left {
            push_unique(*button, &mut seen, &mut left);
        }
        for button in &self.right {
            push_unique(*button, &mut seen, &mut right);
        }
        Self { left, right }
    }
}

fn parse_layout_buttons(text: &str, seen: &mut [bool; 3]) -> Vec<WindowButton> {
    let mut buttons = Vec::new();
    for token in text.split(',') {
        if seen.iter().all(|seen| *seen) {
            break;
        }
        let button = match token.trim() {
            "minimize" => WindowButton::Minimize,
            "maximize" => WindowButton::Maximize,
            "close" => WindowButton::Close,
            _ => continue,
        };
        push_unique(button, seen, &mut buttons);
    }
    buttons
}

fn push_unique(button: WindowButton, seen: &mut [bool; 3], buttons: &mut Vec<WindowButton>) {
    let index = match button {
        WindowButton::Minimize => 0,
        WindowButton::Maximize => 1,
        WindowButton::Close => 2,
    };
    if !seen[index] {
        seen[index] = true;
        buttons.push(button);
    }
}
