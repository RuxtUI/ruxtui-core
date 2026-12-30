use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, px, rems,
};

use super::{Icon, IconName, focus, on_off::OnOff};
use crate::ActiveTheme;

const BOX_RADIUS: f32 = 4.;

/// Checkbox with a label.
///
/// It is controlled: the caller keeps the value, passes it to
/// [`checked`](Self::checked) and updates it in [`on_change`](Self::on_change). Both
/// box and label are clickable, and Space or Enter toggle it while focused.
///
/// ```
/// # use ruxtui::Checkbox;
/// Checkbox::new("terms", "I accept the terms")
///     .checked(true)
///     .on_change(|checked, _window, _cx| println!("{checked}"));
/// ```
#[derive(IntoElement)]
pub struct Checkbox {
    control: OnOff,
}

impl Checkbox {
    /// Creates an unchecked box. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            control: OnOff::new(id.into(), label.into()),
        }
    }

    /// Sets whether it is checked.
    pub fn checked(mut self, checked: bool) -> Self {
        self.control.checked = checked;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control.disabled = disabled;
        self
    }

    /// Called with the new value when the user toggles the box.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.control.on_change = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (focus, focus_visible) = self.control.focus(window, cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        let (fill, border) = if self.control.checked {
            (colors.primary, colors.primary)
        } else {
            (theme.control_fill(), colors.input)
        };

        let indicator = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(1.))
            .rounded(px(BOX_RADIUS))
            .border_1()
            .border_color(if focus_visible { colors.ring } else { border })
            .bg(fill)
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), px(BOX_RADIUS)))
            })
            .when(self.control.checked, |this| {
                this.child(
                    Icon::new(IconName::Check)
                        .size(rems(0.875))
                        .color(colors.primary_foreground),
                )
            });

        self.control.row(Role::CheckBox, &focus, indicator, cx)
    }
}
