// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! Reusable client-side window header bar widget for iced.

use iced::widget::{button, container, mouse_area, row, text};
use iced::window;
use iced::{Alignment, Element, Fill, Length};

use crate::layout::{WindowButton, WindowButtonLayout};
use crate::theme::{header_bar_style, header_button_style};

/// Header bar height in logical pixels.
pub const HEADER_HEIGHT: f32 = 40.0;

/// Default corner radius in logical pixels.
const DEFAULT_RADIUS: f32 = 8.0;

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

/// Builder for a client-side iced header bar.
///
/// The bar is [`HEADER_HEIGHT`] logical pixels tall and centers its title
/// between equal-width left and right control slots. Controls without a
/// matching callback are omitted. The title press area does not bind
/// double-click maximize because iced dispatches press immediately; use
/// `on_drag` only for dragging.
pub struct HeaderBar<Message> {
    title: String,
    id: window::Id,
    layout: WindowButtonLayout,
    radius: f32,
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
            radius: DEFAULT_RADIUS,
            on_drag: None,
            on_minimize: None,
            on_maximize: None,
            on_close: None,
        }
    }

    /// Set container and button corner radius in logical pixels.
    ///
    /// The default radius is `8.0` logical pixels.
    #[must_use]
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Emit `message` on press in the title drag area.
    ///
    /// `message` may be a direct `Message` value or an
    /// `FnOnce(window::Id) -> Message` factory receiving this bar's window id.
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

    /// Emit `message` when the maximize control is pressed.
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
    /// the title area is not interactive. Title text is centered regardless
    /// of how many controls are on each side.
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
            on_drag,
            mut on_minimize,
            mut on_maximize,
            mut on_close,
        } = self;
        let WindowButtonLayout { left, right } = layout;
        let mut left_group = row![];
        let mut left_count = 0_usize;
        for control in left {
            let message =
                take_control_message(control, &mut on_minimize, &mut on_maximize, &mut on_close);
            if let Some(element) = button_for(control, message, radius) {
                left_group = left_group.push(element);
                left_count += 1;
            }
        }
        let mut right_group = row![];
        let mut right_count = 0_usize;
        for control in right {
            let message =
                take_control_message(control, &mut on_minimize, &mut on_maximize, &mut on_close);
            if let Some(element) = button_for(control, message, radius) {
                right_group = right_group.push(element);
                right_count += 1;
            }
        }
        // Reserve equal-width side slots so the title stays centered even
        // when only one side has controls (the default layout has three right).
        let slot_width = left_count.max(right_count) as f32 * 32.0;
        let left_slot = container(left_group)
            .width(Length::Fixed(slot_width))
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Center);
        let right_slot = container(right_group)
            .width(Length::Fixed(slot_width))
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Center);
        // Press starts a window drag. Do not also bind double-click here: iced
        // dispatches press immediately, so drag and maximize would both fire on
        // the same gesture.
        let title_area = container(text(title).size(14))
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);
        let center: Element<'static, Message> = match on_drag {
            Some(message) => mouse_area(title_area).on_press(message).into(),
            None => title_area.into(),
        };
        let bar = row![left_slot, center, right_slot]
            .height(Length::Fixed(HEADER_HEIGHT))
            .align_y(Alignment::Center);
        container(bar)
            .width(Fill)
            .height(Length::Fixed(HEADER_HEIGHT))
            .padding([0, 6])
            .style(move |theme| header_bar_style(theme, radius))
            .into()
    }
}

fn take_control_message<Message>(
    control: WindowButton,
    on_minimize: &mut Option<Message>,
    on_maximize: &mut Option<Message>,
    on_close: &mut Option<Message>,
) -> Option<Message> {
    match control {
        WindowButton::Minimize => on_minimize.take(),
        WindowButton::Maximize => on_maximize.take(),
        WindowButton::Close => on_close.take(),
    }
}

fn button_for<Message>(
    control: WindowButton,
    message: Option<Message>,
    radius: f32,
) -> Option<Element<'static, Message>>
where
    Message: Clone + 'static,
{
    let message = message?;
    let (label, close) = match control {
        WindowButton::Minimize => ("−", false),
        WindowButton::Maximize => ("□", false),
        WindowButton::Close => ("✕", true),
    };
    Some(
        button(text(label).size(15))
            .width(Length::Fixed(32.0))
            .height(Length::Fixed(28.0))
            .padding(0)
            .style(move |theme, status| header_button_style(theme, status, close, radius))
            .on_press(message)
            .into(),
    )
}
