use gpui::{
    App, FocusHandle, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, prelude::*,
};

use crate::tokens::{TextToken as _, text, weight};

/// Name of a form control.
///
/// Give it the control's focus handle and a click on the text moves focus there.
/// [`Checkbox`](super::Checkbox) and [`Switch`](super::Switch) already include
/// their label.
///
/// ```
/// # use gpui::{App, Entity, Focusable};
/// # use ruxtui::{Input, Label};
/// # fn example(email: &Entity<Input>, cx: &App) {
/// Label::new("Email").target(email.focus_handle(cx));
/// # }
/// ```
#[derive(IntoElement)]
pub struct Label {
    text: SharedString,
    target: Option<FocusHandle>,
    disabled: bool,
}

impl Label {
    /// Creates a label.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            target: None,
            disabled: false,
        }
    }

    /// Sets the control that receives focus when the label is clicked.
    pub fn target(mut self, target: FocusHandle) -> Self {
        self.target = Some(target);
        self
    }

    /// Dims the label and ignores clicks, to match a disabled control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Label {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let target = self.target.filter(|_| !self.disabled);
        div()
            .text_token(text::BASE)
            .font_weight(weight::MEDIUM)
            .when(self.disabled, |this| this.opacity(0.5))
            .when_some(target, |this, target| {
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.focus(&target, cx);
                    window.prevent_default();
                })
            })
            .child(self.text)
    }
}
