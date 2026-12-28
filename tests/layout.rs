// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! GTK decoration layout parsing.

use iced_headerbar::{WindowButton, WindowButtonLayout};

fn assert_layout(layout: &WindowButtonLayout, left: &[WindowButton], right: &[WindowButton]) {
    assert_eq!(layout.left.as_slice(), left);
    assert_eq!(layout.right.as_slice(), right);
    for button in left.iter().chain(right) {
        assert!(layout.contains(*button));
    }
}

#[test]
fn default_layout_is_right_minimize_maximize_close() {
    let layout = WindowButtonLayout::default();
    assert_layout(
        &layout,
        &[],
        &[
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
    );
}

#[test]
fn parse_left_and_right_keeps_order() {
    let layout = WindowButtonLayout::parse("close,minimize:maximize").expect("valid layout");
    assert_layout(
        &layout,
        &[WindowButton::Close, WindowButton::Minimize],
        &[WindowButton::Maximize],
    );
}

#[test]
fn parse_without_colon_treats_tokens_as_right() {
    let layout = WindowButtonLayout::parse("close").expect("valid layout");
    assert_layout(&layout, &[], &[WindowButton::Close]);
}

#[test]
fn parse_ignores_unknown_tokens() {
    let layout =
        WindowButtonLayout::parse("menu,icon:minimize,spacer,close").expect("valid layout");
    assert_layout(&layout, &[], &[WindowButton::Minimize, WindowButton::Close]);
}

#[test]
fn parse_deduplicates_across_sides_and_caps_at_three() {
    let layout = WindowButtonLayout::parse("close,minimize,close:minimize,maximize,close,close")
        .expect("valid layout");
    assert_layout(
        &layout,
        &[WindowButton::Close, WindowButton::Minimize],
        &[WindowButton::Maximize],
    );
    assert_eq!(layout.left.len() + layout.right.len(), 3);
}

#[test]
fn parse_rejects_more_than_one_colon() {
    assert!(WindowButtonLayout::parse("minimize:maximize:close").is_none());
    assert!(WindowButtonLayout::parse(":minimize:close").is_none());
    assert!(WindowButtonLayout::parse("close::minimize").is_none());
}

#[test]
fn parse_keeps_valid_empty_layouts_and_rejects_empty_values() {
    assert!(WindowButtonLayout::parse("").is_none());
    assert!(WindowButtonLayout::parse("   ").is_none());
    for value in ["menu,icon", ":", "menu:spacer", ":menu"] {
        let layout = WindowButtonLayout::parse(value).expect("valid empty layout");
        assert!(layout.left.is_empty(), "value {value:?}");
        assert!(layout.right.is_empty(), "value {value:?}");
    }
}

#[test]
fn normalize_removes_duplicates_preserving_first_order() {
    let layout = WindowButtonLayout {
        left: vec![
            WindowButton::Close,
            WindowButton::Minimize,
            WindowButton::Close,
        ],
        right: vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
    };
    let normalized = layout.normalized();
    assert_layout(
        &normalized,
        &[WindowButton::Close, WindowButton::Minimize],
        &[WindowButton::Maximize],
    );
}

#[test]
fn parse_trims_quotes_and_whitespace() {
    let layout = WindowButtonLayout::parse(" \" :minimize,close \" ").expect("quoted layout");
    assert_layout(&layout, &[], &[WindowButton::Minimize, WindowButton::Close]);

    let layout = WindowButtonLayout::parse("close: ").expect("left-only layout");
    assert_layout(&layout, &[WindowButton::Close], &[]);
    assert!(layout.contains(WindowButton::Close));
    assert!(!layout.contains(WindowButton::Minimize));
    assert!(!layout.contains(WindowButton::Maximize));

    let layout = WindowButtonLayout::parse(" minimize , maximize , close ").expect("spaced layout");
    assert_layout(
        &layout,
        &[],
        &[
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
    );
}

#[test]
fn parse_ignores_whitespace_only_and_malformed_quotes() {
    let malformed = WindowButtonLayout::parse(" \"close\" \"minimize\" ")
        .expect("valid tokens, none recognized");
    assert!(malformed.left.is_empty());
    assert!(malformed.right.is_empty());
    assert!(WindowButtonLayout::parse("close, ,minimize").is_some());
    assert!(WindowButtonLayout::parse("\"close\"").is_some());
}
