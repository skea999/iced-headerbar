// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! Reusable client-side window header bar widget for iced.

use std::time::Duration;

use iced::widget::text::Wrapping;
use iced::widget::{button, container, mouse_area, row, text, tooltip};
use iced::window;
use iced::{Alignment, Element, Fill, Font, Length, Padding, font::Weight};

use crate::theme::{header_bar_style, header_button_style};
use iced_gtk_theme::{WindowButton, WindowButtonLayout};

/// Header bar height in logical pixels (COSMIC standard density).
pub const HEADER_HEIGHT: f32 = 47.0;

/// Default top corner radius in logical pixels (COSMIC window radius: 8 + 4).
pub const HEADER_RADIUS: f32 = iced_gtk_theme::WINDOW_RADIUS;

/// Window control hit area in logical pixels.
pub const CONTROL_SIZE: f32 = 32.0;

/// Window control pill radius in logical pixels.
pub const CONTROL_RADIUS: f32 = 16.0;

const TOP_PADDING: f32 = 7.0;
const BOTTOM_PADDING: f32 = 8.0;
const SIDE_PADDING: f32 = 7.0;
const CONTROL_SPACING: f32 = 8.0;
const CONTROL_ICON_SIZE: f32 = 16.0;
const TITLE_SIZE: f32 = 14.0;
const TOOLTIP_DELAY: Duration = Duration::from_millis(350);
const MAXIMIZE_GLYPH: &str = "□";
const RESTORE_GLYPH: &str = "❐";
const MINIMIZE_GLYPH: &str = "−";
const CLOSE_GLYPH: &str = "✕";

/// Convert either a direct message or a `window::Id` message factory.
#[doc(hidden)]
pub trait HeaderMessage<Message, Marker> {
    /// Produce the header message for `id`.
    fn resolve(self, id: window::Id) -> Message;
}

/// Marker for a direct message value.
#[doc(hidden)]
pub struct DirectMessage;

/// Marker for a callback receiving the window id.
#[doc(hidden)]
pub struct MessageFactory;

impl<Message> HeaderMessage<Message, DirectMessage> for Message {
    fn resolve(self, _id: window::Id) -> Message {
        self
    }
}

impl<Message, F> HeaderMessage<Message, MessageFactory> for F
where
    F: FnOnce(window::Id) -> Message,
{
    fn resolve(self, id: window::Id) -> Message {
        self(id)
    }
}

/// Tooltip strings consumed while rendering window controls.
#[derive(Default)]
struct ControlHints {
    minimize: Option<String>,
    maximize: Option<String>,
    restore: Option<String>,
    close: Option<String>,
}

impl ControlHints {
    fn take(&mut self, control: WindowButton, maximized: bool) -> Option<String> {
        match control {
            WindowButton::Minimize => self.minimize.take(),
            WindowButton::Maximize if maximized => {
                self.restore.take().or_else(|| self.maximize.take())
            }
            WindowButton::Maximize => self.maximize.take(),
            WindowButton::Close => self.close.take(),
        }
    }
}

/// Window-control callbacks consumed while rendering the control rows.
struct ControlCallbacks<Message> {
    minimize: Option<Message>,
    maximize: Option<Message>,
    close: Option<Message>,
}

impl<Message> ControlCallbacks<Message> {
    fn take(&mut self, control: WindowButton) -> Option<Message> {
        match control {
            WindowButton::Minimize => self.minimize.take(),
            WindowButton::Maximize => self.maximize.take(),
            WindowButton::Close => self.close.take(),
        }
    }
}

/// Builder for a COSMIC-style client-side iced header bar.
///
/// The bar is [`HEADER_HEIGHT`] logical pixels tall with a transparent
/// surface rounded only at the top corners, a centered 14 px bold title, and
/// [`CONTROL_SIZE`] pill controls between equal-width left and right slots.
/// Controls without a matching callback are omitted. Presses anywhere on the
/// bar outside a control start a window drag, and a double click on the bar
/// emits the maximize callback when one is configured. Optional tooltip text
/// is shown above/below each control on hover.
pub struct HeaderBar<Message> {
    title: String,
    id: window::Id,
    layout: WindowButtonLayout,
    radius: f32,
    maximized: bool,
    hints: ControlHints,
    on_drag: Option<Message>,
    on_minimize: Option<Message>,
    on_maximize: Option<Message>,
    on_close: Option<Message>,
}

impl<Message> HeaderBar<Message> {
    /// Create a header bar for `id` using `title` and button `layout`.
    ///
    /// Manually constructed layouts are normalized to remove duplicates and
    /// cap at three controls across both sides.
    #[must_use]
    pub fn new(title: impl Into<String>, id: window::Id, layout: WindowButtonLayout) -> Self {
        Self {
            title: title.into(),
            id,
            layout: layout.normalized(),
            radius: HEADER_RADIUS,
            maximized: false,
            hints: ControlHints::default(),
            on_drag: None,
            on_minimize: None,
            on_maximize: None,
            on_close: None,
        }
    }

    /// Set the top corner radius of the header surface in logical pixels.
    ///
    /// Window controls always use the pill radius [`CONTROL_RADIUS`]. The
    /// default surface radius is [`HEADER_RADIUS`].
    #[must_use]
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Select the maximized window state.
    ///
    /// When maximized, the maximize control displays the restore glyph and
    /// uses the restore tooltip (falling back to the maximize tooltip).
    #[must_use]
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// Set the tooltip text shown for the minimize control.
    #[must_use]
    pub fn minimize_tooltip(mut self, text: impl Into<String>) -> Self {
        self.hints.minimize = Some(text.into());
        self
    }

    /// Set the tooltip text shown for the maximize control.
    #[must_use]
    pub fn maximize_tooltip(mut self, text: impl Into<String>) -> Self {
        self.hints.maximize = Some(text.into());
        self
    }

    /// Set the tooltip text shown for the restore (maximized maximize) control.
    #[must_use]
    pub fn restore_tooltip(mut self, text: impl Into<String>) -> Self {
        self.hints.restore = Some(text.into());
        self
    }

    /// Set the tooltip text shown for the close control.
    #[must_use]
    pub fn close_tooltip(mut self, text: impl Into<String>) -> Self {
        self.hints.close = Some(text.into());
        self
    }

    /// Emit `message` on press in the header drag area.
    ///
    /// The drag area covers the full bar except the window controls, which
    /// capture their own presses. `message` may be a direct `Message` value
    /// or an `FnOnce(window::Id) -> Message` factory receiving this bar's
    /// window id.
    #[must_use]
    pub fn on_drag<T, Marker>(mut self, message: T) -> Self
    where
        T: HeaderMessage<Message, Marker>,
    {
        self.on_drag = Some(message.resolve(self.id));
        self
    }

    /// Emit `message` when the minimize control is pressed.
    ///
    /// Accepts a direct `Message` or an `FnOnce(window::Id) -> Message`
    /// factory.
    #[must_use]
    pub fn on_minimize<T, Marker>(mut self, message: T) -> Self
    where
        T: HeaderMessage<Message, Marker>,
    {
        self.on_minimize = Some(message.resolve(self.id));
        self
    }

    /// Emit `message` when the maximize control is pressed or the bar is
    /// double-clicked.
    ///
    /// Accepts a direct `Message` or an `FnOnce(window::Id) -> Message`
    /// factory.
    #[must_use]
    pub fn on_maximize<T, Marker>(mut self, message: T) -> Self
    where
        T: HeaderMessage<Message, Marker>,
    {
        self.on_maximize = Some(message.resolve(self.id));
        self
    }

    /// Emit `message` when the close control is pressed.
    ///
    /// Accepts a direct `Message` or an `FnOnce(window::Id) -> Message`
    /// factory.
    #[must_use]
    pub fn on_close<T, Marker>(mut self, message: T) -> Self
    where
        T: HeaderMessage<Message, Marker>,
    {
        self.on_close = Some(message.resolve(self.id));
        self
    }

    /// Render the header bar as an iced element.
    ///
    /// Controls without a matching callback are omitted; without `on_drag`
    /// the bar is not draggable. Title text is centered regardless of how many
    /// controls are on each side and never wraps.
    #[must_use]
    pub fn view(self) -> Element<'static, Message>
    where
        Message: Clone + 'static,
    {
        let Self {
            title,
            id: _,
            layout,
            radius,
            maximized,
            mut hints,
            on_drag,
            on_minimize,
            on_maximize,
            on_close,
        } = self;
        let on_double_click = on_maximize.clone();
        let mut callbacks = ControlCallbacks {
            minimize: on_minimize,
            maximize: on_maximize,
            close: on_close,
        };
        let WindowButtonLayout { left, right } = layout;
        let (left_group, left_count) = control_row(left, maximized, &mut callbacks, &mut hints);
        let (right_group, right_count) = control_row(right, maximized, &mut callbacks, &mut hints);
        // Reserve equal-width side slots so the title stays centered even
        // when only one side has controls (the default layout has three right).
        let max_count = left_count.max(right_count);
        let slot_width = if max_count == 0 {
            0.0
        } else {
            max_count as f32 * CONTROL_SIZE + (max_count - 1) as f32 * CONTROL_SPACING
        };
        let left_slot = container(left_group)
            .width(Length::Fixed(slot_width))
            .height(Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Center);
        let right_slot = container(right_group)
            .width(Length::Fixed(slot_width))
            .height(Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Center);
        let title_area = container(
            text(title)
                .size(TITLE_SIZE)
                .font(Font {
                    weight: Weight::Bold,
                    ..Font::DEFAULT
                })
                .wrapping(Wrapping::None),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .clip(true);
        let bar = row![left_slot, title_area, right_slot]
            .height(Fill)
            .align_y(Alignment::Center);
        let surface: Element<'static, Message> = container(bar)
            .width(Fill)
            .height(Length::Fixed(HEADER_HEIGHT))
            .padding(Padding {
                top: TOP_PADDING,
                right: SIDE_PADDING,
                bottom: BOTTOM_PADDING,
                left: SIDE_PADDING,
            })
            .style(move |theme| header_bar_style(theme, radius))
            .into();
        // Wrap the whole surface so padding and empty side slots drag too.
        // Window control buttons capture their own presses before this runs.
        match (on_drag, on_double_click) {
            (Some(drag), Some(double_click)) => mouse_area(surface)
                .on_press(drag)
                .on_double_click(double_click)
                .into(),
            (Some(drag), None) => mouse_area(surface).on_press(drag).into(),
            (None, Some(double_click)) => mouse_area(surface).on_double_click(double_click).into(),
            (None, None) => surface,
        }
    }
}

fn control_row<Message: Clone + 'static>(
    controls: Vec<WindowButton>,
    maximized: bool,
    callbacks: &mut ControlCallbacks<Message>,
    hints: &mut ControlHints,
) -> (iced::widget::Row<'static, Message>, usize) {
    let mut elements = Vec::new();
    for control in controls {
        let message = callbacks.take(control);
        let hint = hints.take(control, maximized);
        if let Some(element) = button_for(control, message, hint, maximized) {
            elements.push(element);
        }
    }
    let count = elements.len();
    (
        iced::widget::Row::with_children(elements).spacing(CONTROL_SPACING),
        count,
    )
}

fn control_glyph(control: WindowButton, maximized: bool) -> (&'static str, f32) {
    match control {
        WindowButton::Minimize => (MINIMIZE_GLYPH, CONTROL_ICON_SIZE),
        WindowButton::Maximize if maximized => (RESTORE_GLYPH, CONTROL_ICON_SIZE - 1.0),
        WindowButton::Maximize => (MAXIMIZE_GLYPH, CONTROL_ICON_SIZE - 1.0),
        WindowButton::Close => (CLOSE_GLYPH, CONTROL_ICON_SIZE - 1.0),
    }
}

fn button_for<Message>(
    control: WindowButton,
    message: Option<Message>,
    hint: Option<String>,
    maximized: bool,
) -> Option<Element<'static, Message>>
where
    Message: Clone + 'static,
{
    let message = message?;
    let (label, size) = control_glyph(control, maximized);
    let button: Element<'static, Message> = button(
        container(text(label).size(size))
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
    .width(Length::Fixed(CONTROL_SIZE))
    .height(Length::Fixed(CONTROL_SIZE))
    .padding(0)
    .style(|theme, status| header_button_style(theme, status, CONTROL_RADIUS))
    .on_press(message)
    .into();
    Some(match hint {
        Some(hint) => tooltip::Tooltip::new(button, text(hint).size(12), tooltip::Position::Bottom)
            .gap(4)
            .padding(4)
            .delay(TOOLTIP_DELAY)
            .style(container::rounded_box)
            .into(),
        None => button,
    })
}
