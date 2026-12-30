use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, Window, div, prelude::*,
};

use super::Label;
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

/// Form control with its label, help text and error message.
///
/// Add the control with `.child(...)`. The error takes the place of the description,
/// and screen readers announce it when it appears. The control has its own invalid
/// state, such as [`Input::set_invalid`](super::Input::set_invalid).
///
/// ```
/// # use gpui::{App, Entity, Focusable, ParentElement};
/// # use ruxtui::{Field, Input};
/// # fn example(email: &Entity<Input>, cx: &App) {
/// Field::new("email", "Email")
///     .target(email.focus_handle(cx))
///     .description("Only used to sign in.")
///     .child(email.clone());
/// # }
/// ```
#[derive(IntoElement)]
pub struct Field {
    id: ElementId,
    label: SharedString,
    target: Option<FocusHandle>,
    description: Option<SharedString>,
    error: Option<SharedString>,
    disabled: bool,
    children: Vec<AnyElement>,
}

impl Field {
    /// Creates a field without a control. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            target: None,
            description: None,
            error: None,
            disabled: false,
            children: Vec::new(),
        }
    }

    /// Sets the control that receives focus when the label is clicked.
    pub fn target(mut self, target: FocusHandle) -> Self {
        self.target = Some(target);
        self
    }

    /// Adds help text under the control.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Says what is wrong with the value. `None` means that nothing is.
    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// Dims the label and ignores clicks on it, to match a disabled control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for Field {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let mut label = Label::new(self.label.clone()).disabled(self.disabled);
        if let Some(target) = self.target {
            label = label.target(target);
        }
        let message = |color| div().text_color(color).text_token(text::BASE);

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .when_some(self.description.clone(), |this, description| {
                this.aria_description(description)
            })
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .child(
                div()
                    .when(self.error.is_some(), |this| {
                        this.text_color(colors.destructive)
                    })
                    .child(label),
            )
            .children(self.children)
            .map(|this| match (self.error, self.description) {
                (Some(error), _) => this.child(
                    message(colors.destructive)
                        .id("error")
                        .role(Role::Alert)
                        .aria_label(error.clone())
                        .debug_selector(|| "ruxtui-field-error".into())
                        .child(error),
                ),
                (None, Some(description)) => {
                    this.child(message(colors.muted_foreground).child(description))
                }
                (None, None) => this,
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, point, px};

    use super::*;
    use crate::{
        Input,
        components::testing::{draw, measure},
    };

    fn open<'a>(
        cx: &'a mut TestAppContext,
        error: Option<&'static str>,
    ) -> (Entity<Input>, &'a mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let input = cx.new(|cx| Input::new("Email", cx));
        let control = input.clone();
        let focus = input.read_with(cx, |input, cx| input.focus_handle(cx));
        let cx = draw(cx, move || {
            div().w(px(300.)).child(
                Field::new("email", "Email")
                    .target(focus.clone())
                    .description("Only used to sign in.")
                    .error(error)
                    .child(control.clone()),
            )
        });
        (input, cx)
    }

    #[gpui::test]
    fn the_error_takes_the_place_of_the_description(cx: &mut TestAppContext) {
        let label_control_and_message = 20. + 8. + 32. + 8. + 20.;
        let (_, cx) = open(cx, None);
        assert_eq!(measure(cx).1, label_control_and_message);
        assert!(cx.debug_bounds("ruxtui-field-error").is_none());

        let (_, cx) = open(cx, Some("Add an @"));
        assert_eq!(measure(cx).1, label_control_and_message);
        assert!(cx.debug_bounds("ruxtui-field-error").is_some());
    }

    #[gpui::test]
    fn has_no_empty_space_without_messages(cx: &mut TestAppContext) {
        let cx = draw(cx, || Field::new("email", "Email").disabled(true));
        assert_eq!(measure(cx).1, 20.);
    }

    #[gpui::test]
    fn a_click_on_the_label_focuses_the_control(cx: &mut TestAppContext) {
        let (input, cx) = open(cx, None);
        let label = cx.debug_bounds("subject").unwrap().origin + point(px(5.), px(5.));
        cx.simulate_click(label, Modifiers::default());
        let focused = cx.update(|window, cx| input.focus_handle(cx).is_focused(window));
        assert!(focused);
    }
}
