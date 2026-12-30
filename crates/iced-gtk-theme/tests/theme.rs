#![cfg(feature = "theme")]

//! GTK4 palette and generic style API tests for iced-gtk-theme.

use iced::widget::{button, pick_list, text_input};
use iced::{Background, Color, Theme, border::Radius};
use iced_gtk_theme::{
    Gtk4Appearance, Gtk4Colors, WINDOW_RADIUS, content_card, danger_button, error_banner,
    input_style, nav_button, notice_banner, pick_list_style, primary_button, sidebar_panel,
    status_bar, theme_for_appearance, window_background_style,
};

fn appearance() -> Gtk4Appearance {
    Gtk4Appearance {
        present: true,
        dark: true,
        colors: Some(Gtk4Colors {
            background: "#1d2029".to_owned(),
            foreground: "#e4e7f0".to_owned(),
            primary: "#6c9ef8".to_owned(),
            success: "#86c98a".to_owned(),
            warning: "#e6b45c".to_owned(),
            error: "#e56b78".to_owned(),
        }),
        buttons: iced_gtk_theme::WindowButtonLayout::default(),
        theme_name: None,
        font_name: None,
    }
}

#[test]
fn palette_expands_six_gtk_colors_into_tinted_roles() {
    let theme = theme_for_appearance(&appearance());
    let palette = theme.palette();
    let extended = theme.extended_palette();

    assert_eq!(palette.background, Color::from_rgb8(0x1d, 0x20, 0x29));
    assert_eq!(palette.primary, Color::from_rgb8(0x6c, 0x9e, 0xf8));
    assert_eq!(
        extended.danger.base.color,
        Color::from_rgb8(0xe5, 0x6b, 0x78)
    );
    assert_eq!(
        extended.success.base.color,
        Color::from_rgb8(0x86, 0xc9, 0x8a)
    );
    assert_eq!(
        extended.warning.base.color,
        Color::from_rgb8(0xe6, 0xb4, 0x5c)
    );
    assert_ne!(extended.background.weakest.color, palette.background);
    assert_ne!(extended.background.weak.color, palette.background);
    assert_ne!(extended.primary.weak.color, palette.primary);
    assert_ne!(extended.secondary.base.color, palette.background);
}

#[test]
fn generic_styles_track_the_shared_palette() {
    let theme = theme_for_appearance(&appearance());
    let palette = theme.extended_palette();

    let window = window_background_style(&theme);
    assert_eq!(window.border.radius.top_left, WINDOW_RADIUS);
    assert_eq!(window.border.radius.bottom_left, 0.0);

    let sidebar = sidebar_panel(&theme);
    assert_eq!(
        sidebar.background,
        Some(palette.background.weak.color.into())
    );
    let card = content_card(&theme);
    assert_eq!(
        card.background,
        Some(palette.background.weakest.color.into())
    );
    assert_eq!(card.border.radius, Radius::from(12.0));
    assert_eq!(
        status_bar(&theme).background,
        Some(palette.background.weakest.color.into())
    );

    let selected = nav_button(&theme, button::Status::Active, true);
    assert_eq!(
        selected.background,
        Some(Background::Color(palette.primary.weak.color))
    );
    assert_eq!(
        nav_button(&theme, button::Status::Active, false).background,
        None
    );
    assert_eq!(
        primary_button(&theme, button::Status::Active).background,
        Some(Background::Color(palette.primary.base.color))
    );
    assert_eq!(
        danger_button(&theme, button::Status::Active).background,
        Some(Background::Color(palette.danger.base.color))
    );

    let input = input_style(&theme, text_input::Status::Active);
    assert_eq!(input.border.radius, Radius::from(6.0));
    let focused = input_style(&theme, text_input::Status::Focused { is_hovered: false });
    assert_eq!(focused.border.color, palette.primary.base.color);
    let pick = pick_list_style(&theme, pick_list::Status::Opened { is_hovered: true });
    assert_eq!(pick.border.color, palette.primary.base.color);

    assert_ne!(
        error_banner(&theme).background,
        notice_banner(&theme).background
    );
    assert_eq!(error_banner(&theme).text_color, Some(theme.palette().text));
}

#[test]
fn imported_shell_palette_yields_a_dark_theme_without_color_scheme() {
    let home = std::env::temp_dir().join(format!("iced-gtk-theme-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let gtk4 = home.join("gtk-4.0");
    std::fs::create_dir_all(&gtk4).expect("create gtk4 dir");
    std::fs::write(
        gtk4.join("dank-colors.css"),
        "@define-color window_bg_color #1d211b;\n@define-color window_fg_color #e0e4db;\n@define-color accent_bg_color #4caf50;\n@define-color error_bg_color #f2b8b5;\n",
    )
    .expect("write palette");
    std::fs::write(
        gtk4.join("gtk.css"),
        "@import url(\"dank-colors.css\");\nwindowcontrols > button { color: @window_fg_color; }\n",
    )
    .expect("write wrapper");
    let appearance = iced_gtk_theme::read_gtk4_appearance(&home);
    assert!(appearance.dark);
    let theme = theme_for_appearance(&appearance);
    assert_eq!(
        theme.palette().background,
        Color::from_rgb8(0x1d, 0x21, 0x1b)
    );
    assert_eq!(theme.palette().primary, Color::from_rgb8(0x4c, 0xaf, 0x50));
    assert!(theme.extended_palette().is_dark);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn missing_palette_keeps_light_dark_fallback() {
    let light = Gtk4Appearance {
        present: true,
        dark: false,
        ..Gtk4Appearance::default()
    };
    assert_eq!(theme_for_appearance(&light), Theme::Light);
    assert_eq!(
        theme_for_appearance(&Gtk4Appearance::default()),
        Theme::Dark
    );
}
