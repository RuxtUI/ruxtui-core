use gpui::{
    App, CursorStyle, ElementId, FocusHandle, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, Toggled, Window, div, prelude::*, rems, transparent_black,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, weight},
};

/// Appearance of a [`Toggle`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleVariant {
    /// No outline.
    #[default]
    Default,
    /// With an outline.
    Outline,
}

type ChangeHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;

/// Button that stays pressed, such as Bold in a text editor.
///
/// It is controlled: the caller keeps the value, passes it to
/// [`pressed`](Self::pressed) and updates it in [`on_change`](Self::on_change). For
/// a setting with a visible name, use [`Switch`](super::Switch).
///
/// ```
/// # use ruxtui::{IconName, Toggle};
/// Toggle::icon_only("bold", "Bold", IconName::LetterB)
///     .pressed(true)
///     .on_change(|pressed, _window, _cx| println!("{pressed}"));
/// ```
#[derive(IntoElement)]
pub struct Toggle {
    pub(super) id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    icon_only: bool,
    pub(super) pressed: bool,
    pub(super) variant: ToggleVariant,
    pub(super) size: ControlSize,
    pub(super) disabled: bool,
    on_change: Option<ChangeHandler>,
    pub(super) focus: Option<FocusHandle>,
    /// Shortcut that screen readers announce, with the key names of the system.
    pub(super) keyshortcuts: Option<SharedString>,
}

impl Toggle {
    /// Creates a toggle that is not pressed. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            icon_only: false,
            pressed: false,
            variant: ToggleVariant::default(),
            size: ControlSize::default(),
            disabled: false,
            on_change: None,
            focus: None,
            keyshortcuts: None,
        }
    }

    /// Creates a square toggle that shows only an icon. Screen readers announce
    /// `label`.
    pub fn icon_only(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        icon: IconName,
    ) -> Self {
        Self {
            icon_only: true,
            ..Self::new(id, label).icon(icon)
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets whether it is pressed.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new value when the user presses it.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self
            .focus
            .unwrap_or_else(|| focus::handle(&self.id, window, cx));
        let focus_visible = !self.disabled && focus::is_visible(&focus, window);
        let theme = cx.theme();
        let colors = &theme.colors;
        let muted = colors.muted;
        let (radius, icon_size) = match self.size {
            ControlSize::Sm => (theme.radius_sm(), rems(0.875)),
            ControlSize::Md | ControlSize::Lg => (theme.radius, rems(1.)),
        };
        let border = match self.variant {
            _ if focus_visible => colors.ring,
            ToggleVariant::Default => transparent_black(),
            ToggleVariant::Outline => colors.input,
        };

        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .aria_toggled(if self.pressed {
                Toggled::True
            } else {
                Toggled::False
            })
            .when_some(self.keyshortcuts, |this, keys| this.aria_keyshortcuts(keys))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(space::XS)
            .h(self.size.height())
            .map(|this| {
                if self.icon_only {
                    this.w(self.size.height())
                } else {
                    this.px(ControlSize::PADDING)
                }
            })
            .rounded(radius)
            .border_1()
            .border_color(border)
            .when(self.pressed, |this| this.bg(muted))
            .text_color(colors.foreground)
            .text_token(self.size.text())
            .font_weight(weight::MEDIUM)
            .whitespace_nowrap()
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), radius))
            })
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let next = !self.pressed;
                focus::track(this, &focus, cx)
                    .cursor_pointer()
                    .hover(|style| style.bg(muted))
                    .when_some(self.on_change, |this, handler| {
                        this.on_click(move |_, window, cx| handler(&next, window, cx))
                    })
            })
            .children(self.icon.map(|icon| Icon::new(icon).size(icon_size)))
            .when(!self.icon_only, |this| this.child(self.label))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    #[gpui::test]
    fn an_icon_toggle_is_a_square_in_three_sizes(cx: &mut TestAppContext) {
        for (size, side) in [
            (ControlSize::Sm, 28.),
            (ControlSize::Md, 32.),
            (ControlSize::Lg, 36.),
        ] {
            let cx = draw(cx, move || {
                Toggle::icon_only("bold", "Bold", IconName::LetterB)
                    .variant(ToggleVariant::Outline)
                    .size(size)
            });
            assert_eq!(measure(cx), (side, side));
        }
    }

    #[gpui::test]
    fn click_and_keyboard_press_it(cx: &mut TestAppContext) {
        let pressed = Rc::new(Cell::new(false));
        let state = pressed.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            Toggle::new("bold", "Bold")
                .icon(IconName::LetterB)
                .pressed(state.get())
                .on_change(move |pressed, window, _| {
                    state.set(*pressed);
                    window.refresh();
                })
        });
        click(cx, "subject");
        assert!(pressed.get());
        press(cx, "space");
        assert!(!pressed.get());
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            Toggle::new("bold", "Bold")
                .disabled(true)
                .on_change(|_, _, _| panic!("changed"))
        });
        click(cx, "subject");
        press(cx, "tab space");
    }
}
