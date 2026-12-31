use gpui::{
    App, CursorStyle, Div, ElementId, FocusHandle, IntoElement, ParentElement, Role, SharedString,
    Stateful, Styled, Toggled, Window, div, prelude::*,
};

use super::focus;
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

type ChangeHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;

/// What [`Checkbox`](super::Checkbox), [`Switch`](super::Switch) and the options
/// of [`RadioGroup`](super::RadioGroup) share: a
/// labeled on/off control where the whole row is the target.
pub(crate) struct OnOff {
    pub id: ElementId,
    pub label: SharedString,
    pub hides_label: bool,
    pub checked: bool,
    pub disabled: bool,
    pub on_change: Option<ChangeHandler>,
}

impl OnOff {
    pub fn new(id: ElementId, label: SharedString) -> Self {
        Self {
            id,
            label,
            hides_label: false,
            checked: false,
            disabled: false,
            on_change: None,
        }
    }

    /// The control's focus handle, and whether to draw its focus ring.
    pub fn focus(&self, window: &mut Window, cx: &mut App) -> (FocusHandle, bool) {
        let handle = focus::handle(&self.id, window, cx);
        let visible = !self.disabled && focus::is_visible(&handle, window);
        (handle, visible)
    }

    pub fn row(
        self,
        role: Role,
        handle: &FocusHandle,
        indicator: impl IntoElement,
        cx: &App,
    ) -> Stateful<Div> {
        div()
            .id(self.id)
            .role(role)
            .aria_label(self.label.clone())
            .aria_toggled(if self.checked {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex()
            .items_center()
            .gap(space::SM)
            .text_color(cx.theme().colors.foreground)
            .text_token(text::BASE)
            .font_weight(weight::MEDIUM)
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let next = !self.checked;
                focus::track(this, handle, cx)
                    .cursor_pointer()
                    .when_some(self.on_change, |this, handler| {
                        this.on_click(move |_, window, cx| handler(&next, window, cx))
                    })
            })
            .child(indicator)
            .when(!self.hides_label, |this| this.child(self.label))
    }
}
