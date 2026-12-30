// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! GTK4 settings/CSS parsing, safe reads, and iced theme conversion.

use std::fs;
use std::path::{Path, PathBuf};

use iced_headerbar::{
    Gtk4Appearance, Gtk4Colors, WindowButton, WindowButtonLayout, read_gtk4_appearance,
};

#[path = "support/temp.rs"]
mod temp;

fn case(name: &str) -> PathBuf {
    temp::case_dir("iced-headerbar-gtk4", name)
}

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, contents).expect("write fixture file");
}

fn write_gtk4(config_home: &Path, settings: &str, css: &str) {
    let dir = config_home.join("gtk-4.0");
    write(&dir.join("settings.ini"), settings);
    write(&dir.join("gtk.css"), css);
}

fn default_buttons(layout: &WindowButtonLayout) -> bool {
    layout.left.is_empty()
        && layout.right
            == vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ]
}

fn assert_no_settings_values(appearance: &Gtk4Appearance) {
    assert!(appearance.colors.is_none());
    assert!(default_buttons(&appearance.buttons));
    assert!(appearance.theme_name.is_none());
    assert!(appearance.font_name.is_none());
}

fn full_css() -> &'static str {
    r#"
// not a CSS comment, ignored as text
/* @define-color success_color #ff0000; @define-color warning_color #ff0000; */
@define-color window_bg_color #ABC;
@define-color headerbar_bg_color @window_bg_color;
@define-color window_fg_color #AbCdEf;
@define-color headerbar_fg_color @window_fg_color;
@define-color theme_selected_bg_color rgb(17, 34, 51);
@define-color accent_bg_color rgba(255, 0, 128, 0.5);
@define-color success_alias #0F0;
@define-color success_color @success_alias;
@define-color warning_color #123456;
@define-color error_color #11223344;
:root { color-scheme: light; }
"#
}

#[test]
fn missing_gtk4_files_return_defaults() {
    let home = case("missing");
    let appearance = read_gtk4_appearance(&home);
    assert_eq!(appearance, Gtk4Appearance::default());
    assert!(!appearance.present);
    assert!(!appearance.dark);
    assert_no_settings_values(&appearance);
}

#[test]
fn gtk4_only_source_ignores_other_config_sources() {
    let home = case("gtk4-only-source");
    write(
        &home.join("gtk-3.0/settings.ini"),
        "[Settings]\ngtk-decoration-layout=:close\ngtk-application-prefer-dark-theme=true\ngtk-theme-name=GTK3\n",
    );
    write(
        &home.join("kdeglobals"),
        "[WM]\nButtonsOnLeft=XI\nButtonsOnRight=A\n",
    );
    write(
        &home.join("cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"),
        "true\n",
    );
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[test]
fn invalid_utf8_files_fall_back_to_defaults() {
    let home = case("invalid-utf8");
    let dir = home.join("gtk-4.0");
    fs::create_dir_all(&dir).expect("create gtk4 dir");
    fs::write(dir.join("settings.ini"), [0xff, 0xfe, 0xfd]).expect("write invalid settings");
    fs::write(dir.join("gtk.css"), [0xc3, 0x28]).expect("write invalid css");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[test]
fn settings_ini_reads_only_exact_settings_section() {
    let home = case("settings-section");
    write_gtk4(
        &home,
        "[Other]\ngtk-decoration-layout=minimize\ngtk-theme-name=Wrong\ngtk-font-name=Wrong 9\ngtk-application-prefer-dark-theme=true\n[Settings]\n# comment\ngtk-decoration-layout=close:minimize,maximize\ngtk-theme-name=\"Adwaita-dark\"\ngtk-font-name=Cantarell 11\ngtk-application-prefer-dark-theme=yes\n[After]\ngtk-decoration-layout=:close\n",
        "",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert!(appearance.colors.is_none());
    assert_eq!(
        appearance.buttons,
        WindowButtonLayout {
            left: vec![WindowButton::Close],
            right: vec![WindowButton::Minimize, WindowButton::Maximize],
        }
    );
    assert_eq!(appearance.theme_name.as_deref(), Some("Adwaita-dark"));
    assert_eq!(appearance.font_name.as_deref(), Some("Cantarell 11"));
}

#[test]
fn settings_without_settings_section_is_ignored() {
    let home = case("settings-no-section");
    write_gtk4(
        &home,
        "gtk-decoration-layout=:close\ngtk-theme-name=Ignored\n",
        "",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(default_buttons(&appearance.buttons));
    assert!(appearance.theme_name.is_none());
}

#[test]
fn prefer_dark_accepts_boolean_spellings() {
    for value in ["true", "TRUE", "1", "yes", "YES", "on", "On"] {
        let home = case(&format!("bool-true-{value}"));
        write_gtk4(
            &home,
            &format!("[Settings]\ngtk-application-prefer-dark-theme={value}\n"),
            "",
        );
        let appearance = read_gtk4_appearance(&home);
        assert!(appearance.present, "value {value}");
        assert!(appearance.dark, "value {value}");
    }
    for value in [
        "false", "FALSE", "0", "no", "NO", "off", "Off", "invalid", "",
    ] {
        let home = case(&format!("bool-false-{value}"));
        write_gtk4(
            &home,
            &format!("[Settings]\ngtk-application-prefer-dark-theme={value}\n"),
            "",
        );
        let appearance = read_gtk4_appearance(&home);
        assert!(appearance.present, "value {value}");
        assert!(!appearance.dark, "value {value}");
    }
}

#[test]
fn invalid_layout_falls_back_to_default() {
    let home = case("invalid-layout");
    write_gtk4(
        &home,
        "[Settings]\ngtk-decoration-layout=minimize:maximize:close\n",
        "",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(default_buttons(&appearance.buttons));

    // A syntactically valid layout with no supported buttons is preserved as
    // an explicit empty layout instead of falling back to the default.
    write_gtk4(&home, "[Settings]\ngtk-decoration-layout=menu,icon\n", "");
    let empty = read_gtk4_appearance(&home).buttons;
    assert!(empty.left.is_empty());
    assert!(empty.right.is_empty());
}

#[test]
fn css_reads_complete_palette_with_comments_references_and_functions() {
    let home = case("css-complete");
    write_gtk4(&home, "", full_css());
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(default_buttons(&appearance.buttons));
    assert_eq!(
        appearance.colors,
        Some(Gtk4Colors {
            background: "#aabbcc".to_owned(),
            foreground: "#abcdef".to_owned(),
            primary: "#ff008080".to_owned(),
            success: "#00ff00".to_owned(),
            warning: "#123456".to_owned(),
            error: "#11223344".to_owned(),
        })
    );
}

#[test]
fn css_rgb_percentages_and_uppercase_functions_are_normalized() {
    let home = case("css-rgb-percent");
    let css = r#"
@define-color headerbar_bg_color RGB(100%, 0%, 50%);
@define-color headerbar_fg_color rgba(255, 255, 255, 50%);
@define-color accent_bg_color rgb(0, 100, 0);
@define-color success_color rgba(0, 1, 0, 0.5);
@define-color warning_color #0F0;
@define-color error_color #123456;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#ff0080");
    assert_eq!(colors.foreground, "#ffffff80");
    assert_eq!(colors.primary, "#006400");
    assert_eq!(colors.success, "#00010080");
}

#[test]
fn css_malformed_define_color_prefix_is_ignored() {
    let home = case("css-malformed-define");
    let css = r#"
@define-color headerbar_bg_color #aabbcc;
@define-color headerbar_fg_color #ffffff;
@define-color accent_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color error_color #ff0000;
@define-colorheaderbar_bg_color #000000;
@define-color bad.name #000000;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#aabbcc");
}

#[test]
fn css_deep_reference_chain_is_bounded() {
    let home = case("css-deep-chain");
    let mut css = String::from("@define-color headerbar_bg_color @c0;\n");
    for index in 0..64 {
        let next = if index == 63 {
            "#aabbcc".to_owned()
        } else {
            format!("@c{}", index + 1)
        };
        css.push_str(&format!("@define-color c{index} {next};\n"));
    }
    css.push_str(
        "@define-color headerbar_fg_color #ffffff;\n@define-color accent_bg_color #112233;\n@define-color success_color #00ff00;\n@define-color warning_color #ffff00;\n@define-color error_color #ff0000;\n",
    );
    write_gtk4(&home, "", &css);
    assert!(read_gtk4_appearance(&home).colors.is_none());
}

#[test]
fn css_fallback_color_names_use_documented_priority() {
    let home = case("css-fallbacks");
    let css = r#"
@define-color theme_bg_color #010203;
@define-color window_bg_color #a1a2a3;
@define-color theme_fg_color #ffffff;
@define-color window_fg_color #040506;
@define-color theme_selected_bg_color #070809;
@define-color accent_bg_color #b1b2b3;
@define-color success_color #0a0b0c;
@define-color warning_color #0d0e0f;
@define-color error_color #f0f0f0;
@define-color error_bg_color #101112;
@define-color destructive_bg_color #131415;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#a1a2a3");
    assert_eq!(colors.foreground, "#040506");
    assert_eq!(colors.primary, "#b1b2b3");
    assert_eq!(colors.success, "#0a0b0c");
    assert_eq!(colors.warning, "#0d0e0f");
    assert_eq!(colors.error, "#131415");

    let home = case("css-theme-names");
    let css = r#"
@define-color theme_bg_color #010203;
@define-color theme_fg_color #ffffff;
@define-color theme_selected_bg_color #070809;
@define-color success_color #0a0b0c;
@define-color warning_color #0d0e0f;
@define-color error_color #101112;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home).colors.expect("theme palette");
    assert_eq!(colors.background, "#010203");
    assert_eq!(colors.foreground, "#ffffff");
    assert_eq!(colors.primary, "#070809");
    assert_eq!(colors.error, "#101112");
}

#[test]
fn css_partial_or_invalid_palette_returns_none_colors() {
    let home = case("css-partial");
    let partial = r#"
@define-color theme_bg_color #000000;
@define-color theme_fg_color #ffffff;
@define-color theme_selected_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
"#;
    write_gtk4(&home, "", partial);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.colors.is_none());

    let home = case("css-cycle");
    let cycle = r#"
@define-color h @a;
@define-color a @b;
@define-color b @a;
@define-color background @h;
@define-color headerbar_bg_color @a;
@define-color headerbar_fg_color #ffffff;
@define-color accent_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color error_color #ff0000;
"#;
    write_gtk4(&home, "", cycle);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.colors.is_none());
}

#[test]
fn css_invalid_hex_or_rgb_returns_none_colors() {
    let home = case("css-invalid-color");
    let css = r#"
@define-color headerbar_bg_color #12345;
@define-color headerbar_fg_color #ffffff;
@define-color accent_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color error_color rgb(1, 2);
"#;
    write_gtk4(&home, "", css);
    assert!(read_gtk4_appearance(&home).colors.is_none());
}

#[test]
fn color_scheme_overrides_settings_prefer_dark() {
    let home = case("color-scheme");
    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=false\n",
        ":root { color-scheme: dark; }\n",
    );
    assert!(read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        "color-scheme: light;\n",
    );
    assert!(!read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        "/* color-scheme: light; */\n",
    );
    assert!(read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        ":root { --color-scheme: light; my-color-scheme: light; }\n",
    );
    assert!(read_gtk4_appearance(&home).dark);
}

#[test]
fn css_only_appearance_is_present_and_uses_css_darkness() {
    let home = case("css-only");
    let dir = home.join("gtk-4.0");
    write(&dir.join("gtk.css"), "color-scheme: dark;\n");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert_no_settings_values(&appearance);
}

#[test]
fn settings_only_appearance_is_present_without_colors() {
    let home = case("settings-only");
    let dir = home.join("gtk-4.0");
    write(
        &dir.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=:close\n",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(appearance.colors.is_none());
    assert_eq!(appearance.buttons.right, vec![WindowButton::Close]);
}

#[test]
fn oversized_files_are_rejected() {
    let home = case("oversized");
    let dir = home.join("gtk-4.0");
    let mut contents = "[Settings]\ngtk-theme-name=Ignored\n".to_owned();
    contents.extend(std::iter::repeat_n('x', 1024 * 1024));
    write(&dir.join("settings.ini"), &contents);
    let appearance = read_gtk4_appearance(&home);
    assert!(!appearance.present);
    assert!(default_buttons(&appearance.buttons));

    let home = case("oversized-css");
    let dir = home.join("gtk-4.0");
    let mut css = "@define-color success_color #00ff00;\n".to_owned();
    css.extend(std::iter::repeat_n(' ', 1024 * 1024));
    write(&dir.join("gtk.css"), &css);
    let appearance = read_gtk4_appearance(&home);
    assert!(!appearance.present);
    assert!(appearance.colors.is_none());
}

#[test]
fn relative_and_parent_paths_are_rejected() {
    assert_eq!(
        read_gtk4_appearance(Path::new("relative/config")),
        Gtk4Appearance::default()
    );
    let home = case("parent-component");
    write_gtk4(&home, "[Settings]\ngtk-decoration-layout=:close\n", "");
    let with_parent = home.join("gtk-4.0").join("..");
    let appearance = read_gtk4_appearance(&with_parent);
    assert!(!appearance.present);
    assert!(default_buttons(&appearance.buttons));
}

#[cfg(unix)]
#[test]
fn symlinks_and_directories_are_rejected() {
    use std::os::unix::fs::symlink;

    let outside = case("safe-outside");
    let outside_dir = outside.join("gtk-4.0");
    write(
        &outside_dir.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=:close\n",
    );

    // Symlinked gtk-4.0 directory is rejected.
    let home = case("safe-symlink-dir");
    fs::create_dir_all(&home).expect("create config home");
    symlink(&outside_dir, home.join("gtk-4.0")).expect("symlink gtk-4.0 dir");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());

    // Symlinked final files are rejected.
    for name in ["settings.ini", "gtk.css"] {
        let home = case(&format!("safe-symlink-{name}"));
        let gtk4 = home.join("gtk-4.0");
        fs::create_dir_all(&gtk4).expect("create gtk4 dir");
        symlink(outside_dir.join("settings.ini"), gtk4.join(name)).expect("symlink config file");
        assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
    }

    // Symlinked config_home component is rejected.
    let home = case("safe-symlink-home");
    let real_home = home.join("real");
    write_gtk4(&real_home, "[Settings]\ngtk-decoration-layout=:close\n", "");
    let linked_home = home.join("linked");
    symlink(&real_home, &linked_home).expect("symlink config home");
    assert_eq!(
        read_gtk4_appearance(&linked_home),
        Gtk4Appearance::default()
    );

    // Directory where either config file is expected is rejected.
    for name in ["settings.ini", "gtk.css"] {
        let home = case(&format!("safe-dir-{name}"));
        let gtk4 = home.join("gtk-4.0");
        fs::create_dir_all(gtk4.join(name)).expect("create config directory");
        assert!(!read_gtk4_appearance(&home).present);
    }

    // Regular file named gtk-4.0 is rejected.
    let home = case("safe-gtk4-file");
    write(&home.join("gtk-4.0"), "not a directory");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[cfg(target_os = "linux")]
#[test]
fn fifo_config_files_are_rejected_without_hanging() {
    use rustix::fs::{CWD, FileType, Mode, makedev, mknodat};

    for name in ["settings.ini", "gtk.css"] {
        let home = case(&format!("safe-fifo-{name}"));
        let gtk4 = home.join("gtk-4.0");
        fs::create_dir_all(&gtk4).expect("create gtk4 dir");
        mknodat(
            CWD,
            gtk4.join(name),
            FileType::Fifo,
            Mode::RUSR | Mode::WUSR,
            makedev(0, 0),
        )
        .expect("create fifo");
        assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
    }
}

#[test]
fn css_declarations_respect_strings_comments_blocks_and_root_scope() {
    let home = case("css-strings");
    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=false\n",
        ":root { --label: \"color-scheme: dark;\"; }\n",
    );
    assert!(!read_gtk4_appearance(&home).dark);

    let home = case("css-slash-comment");
    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        "// color-scheme: light;\n",
    );
    assert!(read_gtk4_appearance(&home).dark);

    let home = case("css-string-palette");
    let css = r#"
.x {
    --a: "@define-color headerbar_bg_color #010203;";
    --b: "@define-color headerbar_fg_color #040506;";
    --c: "@define-color accent_bg_color #070809;";
    --d: "@define-color success_color #0a0b0c;";
    --e: "@define-color warning_color #0d0e0f;";
    --f: "@define-color error_color #101112;";
}
"#;
    write_gtk4(&home, "", css);
    assert!(read_gtk4_appearance(&home).colors.is_none());

    let home = case("css-comment-in-string");
    let css = format!(
        ".x {{ content: \"/*\"; }}\n{}\ncolor-scheme: dark;\n",
        full_palette("#aabbcc")
    );
    write_gtk4(&home, "", &css);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.dark);
    assert!(appearance.colors.is_some());

    let home = case("css-conditional-blocks");
    let css = format!(
        "@media (prefers-color-scheme: dark) {{ :root {{ color-scheme: dark; }} }}\n@supports (color-scheme: dark) {{ color-scheme: dark; }}\n{}\n",
        full_palette("#aabbcc")
    );
    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=false\n",
        &css,
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(!appearance.dark);
    assert!(appearance.colors.is_some());
}

#[test]
fn css_color_scheme_parsing_is_case_insensitive_and_last_wins() {
    let home = case("css-scheme-case");
    write_gtk4(&home, "", "COLOR-SCHEME: dark;\n");
    assert!(read_gtk4_appearance(&home).dark);

    write_gtk4(&home, "", "color-scheme: light; color-scheme: dark;\n");
    assert!(read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        "color-scheme : light !important;\n",
    );
    assert!(!read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        ":root { --color-scheme: light; my-color-scheme: light; }\n",
    );
    assert!(read_gtk4_appearance(&home).dark);
}

#[test]
fn css_shade_multiplies_hsl_lightness_and_preserves_alpha() {
    let home = case("css-shade-hsl");
    let css = r#"
@define-color headerbar_bg_color shade(#ff0000, 1.25);
@define-color headerbar_fg_color alpha(shade(#ff000080, 1.25), 100%);
@define-color accent_bg_color shade(#ff8000, 10);
@define-color success_color shade(#808080, 0.5);
@define-color warning_color shade(#336699, 0);
@define-color error_color #ff0000;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#ff4040");
    assert_eq!(colors.foreground, "#ff404080");
    assert_eq!(colors.primary, "#ffffff");
    assert_eq!(colors.success, "#404040");
    assert_eq!(colors.warning, "#000000");
}

#[test]
fn css_supports_named_colors_alpha_shade_mix_and_space_rgb() {
    let home = case("css-color-functions");
    let css = r#"
@define-color base #336699;
@define-color headerbar_bg_color alpha(@base, 50%);
@define-color headerbar_fg_color white;
@define-color accent_bg_color shade(#ff8000, 0.5);
@define-color success_color mix(#000000, #ffffff, 25%);
@define-color warning_color rgb(255 0 0 / 50%);
@define-color error_color rebeccapurple;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#33669980");
    assert_eq!(colors.foreground, "#ffffff");
    assert_eq!(colors.primary, "#804000");
    assert_eq!(colors.success, "#404040");
    assert_eq!(colors.warning, "#ff000080");
    assert_eq!(colors.error, "#663399");

    // GTK's alpha(color, ratio) multiplies the existing alpha channel.
    let home = case("css-alpha-compound");
    write_gtk4(
        &home,
        "",
        "@define-color headerbar_bg_color alpha(#ff000080, 50%);\n@define-color headerbar_fg_color #ffffff;\n@define-color accent_bg_color #112233;\n@define-color success_color #00ff00;\n@define-color warning_color #ffff00;\n@define-color error_color #ff0000;\n",
    );
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#ff000040");

    let home = case("css-hex-rgba-transparent");
    let css = r#"
@define-color headerbar_bg_color #f00a;
@define-color headerbar_fg_color transparent;
@define-color accent_bg_color rgb(0, 100, 0);
@define-color success_color #00ff00;
@define-color warning_color #0f0a;
@define-color error_color #123456;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#ff0000aa");
    assert_eq!(colors.foreground, "#00000000");
    assert_eq!(colors.warning, "#00ff00aa");
}

#[test]
fn css_invalid_preferred_names_fall_back_to_next_name() {
    let home = case("css-fallback-invalid");
    let css = r#"
@define-color headerbar_bg_color @missing;
@define-color window_bg_color #112233;
@define-color headerbar_fg_color #12345;
@define-color window_fg_color #ffffff;
@define-color accent_bg_color nope;
@define-color theme_selected_bg_color #070809;
@define-color success_color #0a0b0c;
@define-color warning_color #0d0e0f;
@define-color error_bg_color #101112;
@define-color error_color #131415;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#112233");
    assert_eq!(colors.foreground, "#ffffff");
    assert_eq!(colors.primary, "#070809");
    assert_eq!(colors.error, "#101112");
}

#[test]
fn css_reference_depth_boundary_is_enforced() {
    fn chain(edges: usize) -> String {
        let mut css = String::from("@define-color headerbar_bg_color @c0;\n");
        for index in 0..edges - 1 {
            css.push_str(&format!("@define-color c{index} @c{};\n", index + 1));
        }
        css.push_str(&format!(
            "@define-color c{} #aabbcc;\n{}\n",
            edges - 1,
            full_palette_tail()
        ));
        css
    }

    let home = case("css-chain-31");
    write_gtk4(&home, "", &chain(31));
    assert!(read_gtk4_appearance(&home).colors.is_some());

    let home = case("css-chain-32");
    write_gtk4(&home, "", &chain(32));
    assert!(read_gtk4_appearance(&home).colors.is_none());
}

#[test]
fn css_adversarial_repeated_color_scheme_is_bounded() {
    let home = case("css-scheme-repeated");
    let css = format!("color-scheme:{}", "color-scheme:".repeat(30_000));
    write_gtk4(&home, "", &css);
    assert!(!read_gtk4_appearance(&home).dark);
}

#[test]
fn settings_ini_lexical_variants_and_malformed_section() {
    let home = case("settings-lexical");
    let contents = "\u{feff}[ Settings ]\r\n; semicolon comment\r\n# hash comment\r\ngtk-theme-name = 'First'\r\ngtk-font-name = \"Font 11\"\r\ngtk-application-prefer-dark-theme = yes\r\ngtk-decoration-layout = \"close:minimize\"\r\ngtk-theme-name = 'Last'\r\n[settings]\r\ngtk-theme-name = Wrong\r\n";
    write_gtk4(&home, contents, "");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert_eq!(appearance.theme_name.as_deref(), Some("Last"));
    assert_eq!(appearance.font_name.as_deref(), Some("Font 11"));
    assert_eq!(
        appearance.buttons,
        WindowButtonLayout {
            left: vec![WindowButton::Close],
            right: vec![WindowButton::Minimize],
        }
    );

    let home = case("settings-malformed-section");
    write_gtk4(
        &home,
        "[Settings]\ngtk-theme-name=Before\n[malformed\ngtk-theme-name=AfterMalformed\n",
        "",
    );
    assert_eq!(
        read_gtk4_appearance(&home).theme_name.as_deref(),
        Some("Before")
    );
}

#[test]
fn exact_size_limit_is_enforced_for_both_files() {
    const MAX: usize = 1024 * 1024;
    let base = "[Settings]\ngtk-theme-name=ok\n";
    let mut settings = base.to_owned();
    settings.push_str(&"#".repeat(MAX - base.len()));
    assert_eq!(settings.len(), MAX);

    let home = case("exact-max-settings");
    let dir = home.join("gtk-4.0");
    write(&dir.join("settings.ini"), &settings);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert_eq!(appearance.theme_name.as_deref(), Some("ok"));

    settings.push('#');
    let home = case("over-max-settings");
    let dir = home.join("gtk-4.0");
    write(&dir.join("settings.ini"), &settings);
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());

    let base = "color-scheme: dark;\n";
    let mut css = base.to_owned();
    css.push_str(&" ".repeat(MAX - base.len()));
    assert_eq!(css.len(), MAX);
    let home = case("exact-max-css");
    let dir = home.join("gtk-4.0");
    write(&dir.join("gtk.css"), &css);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);

    css.push(' ');
    let home = case("over-max-css");
    let dir = home.join("gtk-4.0");
    write(&dir.join("gtk.css"), &css);
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[test]
fn invalid_or_oversized_one_file_keeps_other_file_results() {
    let home = case("mixed-invalid-utf8");
    let dir = home.join("gtk-4.0");
    fs::create_dir_all(&dir).expect("create gtk4 dir");
    fs::write(dir.join("settings.ini"), [0xff, 0xfe]).expect("write invalid settings");
    write(
        &dir.join("gtk.css"),
        &format!("color-scheme: dark;\n{}", full_palette("#aabbcc")),
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert!(appearance.colors.is_some());
    assert!(default_buttons(&appearance.buttons));
    assert!(appearance.theme_name.is_none());
    assert!(appearance.font_name.is_none());

    let home = case("mixed-oversized-css");
    write_gtk4(
        &home,
        "[Settings]\ngtk-decoration-layout=:close\ngtk-application-prefer-dark-theme=true\n",
        "",
    );
    let mut css = String::from("color-scheme: light;\n");
    css.extend(std::iter::repeat_n(' ', 1024 * 1024));
    write(&home.join("gtk-4.0/gtk.css"), &css);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert!(appearance.colors.is_none());
    assert_eq!(appearance.buttons.right, vec![WindowButton::Close]);
}

#[cfg(unix)]
#[test]
fn symlinked_one_file_keeps_other_file_results_and_non_utf8_paths_work() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::symlink;

    let home = case("mixed-symlink");
    let dir = home.join("gtk-4.0");
    let outside = case("mixed-symlink-outside");
    write(
        &outside.join("settings.ini"),
        "[Settings]\ngtk-theme-name=Outside\n",
    );
    fs::create_dir_all(&dir).expect("create gtk4 dir");
    symlink(outside.join("settings.ini"), dir.join("settings.ini")).expect("symlink settings");
    write(&dir.join("gtk.css"), "color-scheme: dark;\n");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert!(appearance.theme_name.is_none());

    let home = case("mixed-symlink-css");
    write_gtk4(&home, "[Settings]\ngtk-theme-name=Inside\n", "");
    let gtk4 = home.join("gtk-4.0");
    fs::remove_file(gtk4.join("gtk.css")).expect("remove css");
    symlink(outside.join("settings.ini"), gtk4.join("gtk.css")).expect("symlink css");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert_eq!(appearance.theme_name.as_deref(), Some("Inside"));
    assert!(appearance.colors.is_none());

    let root = case("non-utf8-root");
    let weird = root.join(OsString::from_vec(b"cfg-\xff".to_vec()));
    write_gtk4(&weird, "[Settings]\ngtk-theme-name=NonUtf8\n", "");
    let appearance = read_gtk4_appearance(&weird);
    assert!(appearance.present);
    assert_eq!(appearance.theme_name.as_deref(), Some("NonUtf8"));
}

#[test]
fn empty_files_count_as_present_and_empty_config_path_is_rejected() {
    let home = case("empty-files");
    write_gtk4(&home, "", "");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(appearance.colors.is_none());
    assert!(default_buttons(&appearance.buttons));
    assert_eq!(
        read_gtk4_appearance(Path::new("")),
        Gtk4Appearance::default()
    );
}

#[test]
fn css_import_reads_local_shell_palette() {
    let home = case("css-import");
    let dir = home.join("gtk-4.0");
    write(
        &dir.join("dank-colors.css"),
        r#"
/* shell palette */
@define-color window_bg_color #1d211b;
@define-color window_fg_color #e0e4db;
@define-color accent_bg_color #4caf50;
@define-color success_color #9ece6a;
@define-color warning_color #e0af68;
@define-color error_bg_color #f2b8b5;
"#,
    );
    write_gtk4(
        &home,
        "[Settings]\ngtk-theme-name=Adwaita\n",
        "@import url(\"dank-colors.css\");\n:root { color-scheme: dark; }\n",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    let colors = appearance.colors.expect("imported palette");
    assert_eq!(colors.background, "#1d211b");
    assert_eq!(colors.foreground, "#e0e4db");
    assert_eq!(colors.primary, "#4caf50");
    assert_eq!(colors.error, "#f2b8b5");

    // Quoted-string imports also work.
    write_gtk4(&home, "", "@import \"dank-colors.css\";\n");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.dark);
    assert_eq!(
        appearance.colors.expect("quoted import palette").background,
        "#1d211b"
    );
}

#[test]
fn incomplete_imported_palette_derives_success_and_warning() {
    let home = case("css-import-incomplete");
    write(
        &home.join("gtk-4.0/dank-colors.css"),
        "@define-color window_bg_color #1d211b;\n@define-color window_fg_color #e0e4db;\n@define-color accent_bg_color #4caf50;\n@define-color error_bg_color #f2b8b5;\n",
    );
    write_gtk4(&home, "", "@import url(\"dank-colors.css\");\n");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.dark);
    let colors = appearance.colors.expect("derived DMS palette");
    assert_eq!(colors.background, "#1d211b");
    assert_eq!(colors.primary, "#4caf50");
    assert_eq!(colors.success, "#4caf50");
    assert_eq!(colors.warning, "#9fb483");
    assert_eq!(colors.error, "#f2b8b5");
}

#[test]
fn css_import_rejects_unsafe_targets_and_bounds_cycles() {
    use std::os::unix::fs::symlink;

    let home = case("css-import-unsafe");
    let dir = home.join("gtk-4.0");
    write(&home.join("outside.css"), &full_palette("#123456"));
    for css in [
        "@import url(\"../outside.css\");\n",
        "@import url(\"/etc/passwd\");\n",
        "@import url(\"missing.css\");\n",
        "@import url(\"dank-colors.css\") screen;\n",
    ] {
        write_gtk4(&home, "", css);
        assert!(
            read_gtk4_appearance(&home).colors.is_none(),
            "unsafe import accepted: {css}"
        );
    }
    symlink(home.join("outside.css"), dir.join("linked.css")).expect("symlink import");
    write_gtk4(&home, "", "@import url(\"linked.css\");\n");
    assert!(read_gtk4_appearance(&home).colors.is_none());

    // Cyclic imports terminate and still expose the definitions they contain.
    write(&dir.join("a.css"), "@import url(\"b.css\");\n");
    write(
        &dir.join("b.css"),
        &format!("@import url(\"a.css\");\n{}", full_palette("#234567")),
    );
    write_gtk4(&home, "", "@import url(\"a.css\");\n");
    let appearance = read_gtk4_appearance(&home);
    assert_eq!(
        appearance.colors.expect("cyclic palette").background,
        "#234567"
    );
}

fn full_palette(background: &str) -> String {
    format!(
        "@define-color headerbar_bg_color {background};\n{}",
        full_palette_tail()
    )
}

fn full_palette_tail() -> &'static str {
    "@define-color headerbar_fg_color #ffffff;\n@define-color accent_bg_color #112233;\n@define-color success_color #00ff00;\n@define-color warning_color #ffff00;\n@define-color error_color #ff0000;\n"
}

#[cfg(feature = "widget")]
mod widget_tests {
    use std::cell::Cell;

    use iced::Element;
    use iced::window;

    use super::*;
    use iced_headerbar::{CONTROL_RADIUS, CONTROL_SIZE, HEADER_HEIGHT, HEADER_RADIUS, HeaderBar};

    #[derive(Clone, Debug)]
    enum DirectMessage {
        Drag,
        Minimize,
        Maximize,
        Close,
    }

    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    enum WindowMessage {
        Drag(window::Id),
        Minimize(window::Id),
        Maximize(window::Id),
        Close(window::Id),
    }

    #[test]
    fn header_bar_geometry_matches_cosmic_defaults() {
        assert_eq!(HEADER_HEIGHT, 47.0);
        assert_eq!(HEADER_RADIUS, 12.0);
        assert_eq!(CONTROL_SIZE, 32.0);
        assert_eq!(CONTROL_RADIUS, 16.0);
    }

    #[test]
    fn header_bar_builds_views_with_and_without_callbacks() {
        let id = window::Id::unique();
        let layout = WindowButtonLayout::default();
        let view: Element<'static, DirectMessage> = HeaderBar::new("Title", id, layout.clone())
            .radius(8.0)
            .on_drag(DirectMessage::Drag)
            .on_minimize(DirectMessage::Minimize)
            .on_maximize(DirectMessage::Maximize)
            .on_close(DirectMessage::Close)
            .view();
        let _ = view;

        let view: Element<'static, WindowMessage> = HeaderBar::new("Title", id, layout.clone())
            .radius(8.0)
            .on_drag(WindowMessage::Drag)
            .on_minimize(WindowMessage::Minimize)
            .on_maximize(WindowMessage::Maximize)
            .on_close(WindowMessage::Close)
            .view();
        let _ = view;

        let view: Element<'static, DirectMessage> = HeaderBar::new("Title", id, layout)
            .maximized(true)
            .minimize_tooltip("Minimize")
            .maximize_tooltip("Maximize")
            .restore_tooltip("Restore")
            .close_tooltip("Close")
            .on_drag(DirectMessage::Drag)
            .on_minimize(DirectMessage::Minimize)
            .on_maximize(DirectMessage::Maximize)
            .on_close(DirectMessage::Close)
            .view();
        let _ = view;
        let view: Element<'static, DirectMessage> =
            HeaderBar::new("Title", id, WindowButtonLayout::default()).view();
        let _ = view;
    }

    #[test]
    fn header_bar_accepts_partial_callbacks_and_oversized_manual_layouts() {
        let id = window::Id::unique();
        let layout = WindowButtonLayout {
            left: vec![WindowButton::Close; 8],
            right: vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ],
        };
        let view: Element<'static, DirectMessage> = HeaderBar::new("Title", id, layout)
            .on_close(DirectMessage::Close)
            .on_minimize(DirectMessage::Minimize)
            .view();
        let _ = view;
    }

    #[test]
    fn callback_factories_receive_exact_window_id() {
        let id = window::Id::unique();
        let calls = Cell::new(0_u8);
        let expected = id;
        let mark = |bit: u8| {
            let calls = &calls;
            move |received: window::Id| {
                assert_eq!(received, expected);
                calls.set(calls.get() | bit);
                use_bit(bit)
            }
        };
        fn use_bit(bit: u8) -> DirectMessage {
            match bit {
                1 => DirectMessage::Drag,
                2 => DirectMessage::Minimize,
                4 => DirectMessage::Maximize,
                _ => DirectMessage::Close,
            }
        }
        let view: Element<'static, DirectMessage> =
            HeaderBar::new("Title", id, WindowButtonLayout::default())
                .on_drag(mark(1))
                .on_minimize(mark(2))
                .on_maximize(mark(4))
                .on_close(mark(8))
                .view();
        let _ = view;
        assert_eq!(calls.get(), 0b1111);
    }
}

#[cfg(feature = "widget")]
mod theme_tests {
    use iced::Color;
    use iced::Theme;
    use iced::widget::button;

    use super::*;
    use iced_headerbar::{
        HEADER_RADIUS, header_bar_style, header_button_style, iced_theme, parse_color,
    };

    fn colors() -> Gtk4Colors {
        Gtk4Colors {
            background: "#0a0b0c".to_owned(),
            foreground: "#eeeeee".to_owned(),
            primary: "#ff0000".to_owned(),
            success: "#00ff00".to_owned(),
            warning: "#ffff00".to_owned(),
            error: "#0000ff".to_owned(),
        }
    }

    #[test]
    fn complete_colors_produce_custom_gtk4_theme() {
        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: Some(colors()),
            ..Gtk4Appearance::default()
        };
        let theme = iced_theme(&appearance);
        assert_eq!(theme.to_string(), "gtk4");
        let palette = theme.palette();
        assert_eq!(palette.background, iced::Color::from_rgb8(0x0a, 0x0b, 0x0c));
        assert_eq!(palette.text, iced::Color::from_rgb8(0xee, 0xee, 0xee));
        assert_eq!(palette.primary, iced::Color::from_rgb8(0xff, 0x00, 0x00));
        assert_eq!(palette.success, iced::Color::from_rgb8(0x00, 0xff, 0x00));
        assert_eq!(palette.warning, iced::Color::from_rgb8(0xff, 0xff, 0x00));
        assert_eq!(palette.danger, iced::Color::from_rgb8(0x00, 0x00, 0xff));
    }

    #[test]
    fn complete_colors_win_regardless_of_present_and_dark_flags() {
        let appearance = Gtk4Appearance {
            present: false,
            dark: false,
            colors: Some(colors()),
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&appearance).to_string(), "gtk4");
    }

    #[test]
    fn fallback_uses_dark_by_default_and_light_for_present_light() {
        assert_eq!(iced_theme(&Gtk4Appearance::default()), Theme::Dark);

        let light = Gtk4Appearance {
            present: true,
            dark: false,
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&light), Theme::Light);

        let dark = Gtk4Appearance {
            present: true,
            dark: true,
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&dark), Theme::Dark);

        let absent_light = Gtk4Appearance {
            present: false,
            dark: false,
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&absent_light), Theme::Dark);
    }

    #[test]
    fn invalid_custom_colors_fall_back_to_present_or_dark() {
        let invalid = Gtk4Colors {
            background: "not-a-color".to_owned(),
            ..colors()
        };
        let appearance = Gtk4Appearance {
            present: true,
            dark: false,
            colors: Some(invalid.clone()),
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&appearance), Theme::Light);

        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: Some(invalid),
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&appearance), Theme::Dark);
    }

    #[test]
    fn invalid_palette_field_at_each_slot_falls_back() {
        for slot in 0..6 {
            let mut bad = colors();
            let field = match slot {
                0 => &mut bad.background,
                1 => &mut bad.foreground,
                2 => &mut bad.primary,
                3 => &mut bad.success,
                4 => &mut bad.warning,
                _ => &mut bad.error,
            };
            *field = "#12345".to_owned();
            let appearance = Gtk4Appearance {
                present: true,
                dark: false,
                colors: Some(bad),
                ..Gtk4Appearance::default()
            };
            assert_eq!(iced_theme(&appearance), Theme::Light, "slot {slot}");
        }
    }

    #[test]
    fn custom_theme_accepts_short_hex_alpha_and_rgba_hex() {
        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: Some(Gtk4Colors {
                background: "#abc".to_owned(),
                foreground: "#11223344".to_owned(),
                ..colors()
            }),
            ..Gtk4Appearance::default()
        };
        let palette = iced_theme(&appearance).palette();
        assert_eq!(palette.background, iced::Color::from_rgb8(0xaa, 0xbb, 0xcc));
        assert_eq!(
            palette.text,
            iced::Color::from_rgba8(0x11, 0x22, 0x33, 0x44 as f32 / 255.0)
        );
    }

    #[test]
    fn parse_color_formats_and_rejects_invalid_values() {
        assert_eq!(
            parse_color("#abc"),
            Some(Color::from_rgb8(0xaa, 0xbb, 0xcc))
        );
        assert_eq!(
            parse_color("#abcd"),
            Some(Color::from_rgba8(0xaa, 0xbb, 0xcc, 0xdd as f32 / 255.0))
        );
        assert_eq!(
            parse_color("#AABBCC"),
            Some(Color::from_rgb8(0xaa, 0xbb, 0xcc))
        );
        assert_eq!(
            parse_color("#11223344"),
            Some(Color::from_rgba8(0x11, 0x22, 0x33, 0x44 as f32 / 255.0))
        );
        for invalid in [
            "abc",
            "#",
            "#12",
            "#12345",
            "#1234567",
            "#123456789",
            "#ggg",
            " #abc",
            "#abc ",
        ] {
            assert_eq!(parse_color(invalid), None, "value {invalid:?}");
        }
    }

    #[test]
    fn header_styles_are_transparent_with_top_only_corners() {
        let custom = Theme::custom(
            "gtk4-test",
            iced::theme::Palette {
                background: Color::from_rgb8(0x0a, 0x0b, 0x0c),
                text: Color::from_rgb8(0x11, 0x22, 0x33),
                primary: Color::from_rgb8(0xff, 0x00, 0x00),
                success: Color::from_rgb8(0x00, 0xff, 0x00),
                warning: Color::from_rgb8(0xff, 0xff, 0x00),
                danger: Color::from_rgb8(0x00, 0x00, 0xff),
            },
        );
        for theme in [Theme::Dark, Theme::Light, custom] {
            let bar = header_bar_style(&theme, HEADER_RADIUS);
            assert_eq!(bar.background, None);
            assert_eq!(bar.text_color, Some(theme.palette().text));
            assert_eq!(
                bar.border.radius,
                iced::border::Radius {
                    top_left: HEADER_RADIUS,
                    top_right: HEADER_RADIUS,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                }
            );
        }
    }

    #[test]
    fn header_button_styles_use_text_colour_overlays() {
        let custom = Theme::custom(
            "gtk4-test",
            iced::theme::Palette {
                background: Color::from_rgb8(0x0a, 0x0b, 0x0c),
                text: Color::from_rgb8(0x11, 0x22, 0x33),
                primary: Color::from_rgb8(0xff, 0x00, 0x00),
                success: Color::from_rgb8(0x00, 0xff, 0x00),
                warning: Color::from_rgb8(0xff, 0xff, 0x00),
                danger: Color::from_rgb8(0x00, 0x00, 0xff),
            },
        );
        for theme in [Theme::Dark, Theme::Light, custom] {
            let text = theme.palette().text;
            for status in [button::Status::Active, button::Status::Disabled] {
                let style = header_button_style(&theme, status, 16.0);
                assert_eq!(style.background, None);
                assert_eq!(style.text_color, text);
                assert_eq!(style.border.radius, 16.0.into());
            }
            for (status, expected_alpha) in [
                (button::Status::Hovered, 0.10),
                (button::Status::Pressed, 0.16),
            ] {
                let style = header_button_style(&theme, status, 16.0);
                assert_eq!(style.text_color, text);
                assert_eq!(style.border.radius, 16.0.into());
                match style.background {
                    Some(iced::Background::Color(color)) => {
                        assert!((color.a - expected_alpha).abs() < 1e-6);
                        assert_eq!(color.r, text.r);
                        assert_eq!(color.g, text.g);
                        assert_eq!(color.b, text.b);
                    }
                    other => panic!("expected colour overlay, got {other:?}"),
                }
            }
        }
    }
}
