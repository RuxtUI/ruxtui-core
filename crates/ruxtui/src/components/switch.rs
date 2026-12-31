use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, ElementId, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, Window, div, ease_in_out, prelude::*, px,
};

use super::{focus, on_off::OnOff};
use crate::ActiveTheme;

const TRACK_WIDTH: f32 = 32.;
const TRACK_HEIGHT: f32 = 18.4;
const THUMB: f32 = 16.;
const TRAVEL: f32 = THUMB - 2.;
const SLIDE: Duration = Duration::from_millis(150);

struct Slide {
    checked: bool,
    has_moved: bool,
}

/// Switch with a label, for a setting that takes effect at once.
///
/// It is controlled, like [`Checkbox`](super::Checkbox): the caller keeps the
/// value and updates it in [`on_change`](Self::on_change).
///
/// ```
/// # use ruxtui::Switch;
/// Switch::new("wifi", "Wi-Fi")
///     .checked(true)
///     .on_change(|checked, _window, _cx| println!("{checked}"));
/// ```
#[derive(IntoElement)]
pub struct Switch {
    control: OnOff,
}

impl Switch {
    /// Creates a switch that is off. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            control: OnOff::new(id.into(), label.into()),
        }
    }

    /// Sets whether it is on.
    pub fn checked(mut self, checked: bool) -> Self {
        self.control.checked = checked;
        self
    }

    /// Leaves the label to screen readers, for when a text next to the control already
    /// says the same.
    pub fn hide_label(mut self, hide_label: bool) -> Self {
        self.control.hides_label = hide_label;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control.disabled = disabled;
        self
    }

    /// Called with the new value when the user flips the switch.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.control.on_change = Some(Box::new(handler));
        self
    }

    /// Whether the value changed since the switch first appeared, so that it does
    /// not slide into place when a screen opens.
    fn has_moved(&self, window: &mut Window, cx: &mut App) -> bool {
        let checked = self.control.checked;
        let key = ElementId::from((self.control.id.clone(), "slide"));
        let slide = window.use_keyed_state(key, cx, |_, _| Slide {
            checked,
            has_moved: false,
        });
        slide.update(cx, |slide, _| {
            slide.has_moved |= slide.checked != checked;
            slide.checked = checked;
            slide.has_moved
        })
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (focus, focus_visible) = self.control.focus(window, cx);
        let has_moved = self.has_moved(window, cx);
        let checked = self.control.checked;
        let theme = cx.theme();
        let colors = &theme.colors;

        let track = match (checked, theme.is_dark()) {
            (true, _) => colors.primary,
            (false, true) => colors.input.opacity(0.8),
            (false, false) => colors.input,
        };
        let thumb_color = match (checked, theme.is_dark()) {
            (_, false) => colors.background,
            (true, true) => colors.primary_foreground,
            (false, true) => colors.foreground,
        };
        let radius = px(TRACK_HEIGHT / 2.);
        let thumb = div()
            .size(px(THUMB))
            .rounded_full()
            .bg(thumb_color)
            .left(px(if checked { TRAVEL } else { 0. }));

        let indicator = div()
            .flex()
            .flex_none()
            .items_center()
            .w(px(TRACK_WIDTH))
            .h(px(TRACK_HEIGHT))
            .rounded(radius)
            .border_1()
            .border_color(if focus_visible {
                colors.ring
            } else {
                gpui::transparent_black()
            })
            .bg(track)
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), radius))
            })
            .map(|this| {
                if !has_moved {
                    return this.child(thumb);
                }
                this.child(thumb.with_animation(
                    if checked { "on" } else { "off" },
                    Animation::new(SLIDE).with_easing(ease_in_out),
                    move |thumb, progress| {
                        let position = if checked { progress } else { 1. - progress };
                        thumb.left(px(TRAVEL * position))
                    },
                ))
            });

        self.control
            .row(Role::Switch, &focus, indicator.id("track"), cx)
    }
}
