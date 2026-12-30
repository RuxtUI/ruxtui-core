use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*,
};

use super::{Button, button::Joined};

/// Related buttons joined in one row.
///
/// Give every button the same variant and size. To keep a choice pressed, use
/// [`ToggleGroup`](super::ToggleGroup).
///
/// ```
/// # use ruxtui::{Button, ButtonGroup, ButtonVariant};
/// ButtonGroup::new("history", "History").buttons([
///     Button::new("undo", "Undo").variant(ButtonVariant::Outline),
///     Button::new("redo", "Redo").variant(ButtonVariant::Outline),
/// ]);
/// ```
#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    label: SharedString,
    buttons: Vec<Button>,
}

impl ButtonGroup {
    /// Creates an empty group. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            buttons: Vec::new(),
        }
    }

    /// Sets the buttons, from left to right.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = Button>) -> Self {
        self.buttons = buttons.into_iter().collect();
        self
    }
}

impl RenderOnce for ButtonGroup {
    fn render(mut self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let count = self.buttons.len();
        for (index, button) in self.buttons.iter_mut().enumerate() {
            button.joined = Some(Joined {
                first: index == 0,
                last: index + 1 == count,
            });
        }
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .children(self.buttons)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::TestAppContext;

    use super::*;
    use crate::{
        ButtonVariant, IconName,
        components::testing::{draw, measure, press},
    };

    fn width(cx: &mut TestAppContext, variant: ButtonVariant) -> f32 {
        measure(draw(cx, move || {
            ButtonGroup::new("history", "History").buttons(
                (0..3).map(|id| Button::icon_only(id, "Step", IconName::Undo).variant(variant)),
            )
        }))
        .0
    }

    #[gpui::test]
    fn only_filled_buttons_have_a_gap(cx: &mut TestAppContext) {
        assert_eq!(width(cx, ButtonVariant::Outline), 3. * 32.);
        assert_eq!(width(cx, ButtonVariant::Secondary), 3. * 32. + 2.);
    }

    #[gpui::test]
    fn tab_stops_at_every_button(cx: &mut TestAppContext) {
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let log = clicks.clone();
        let cx = draw(cx, move || {
            ButtonGroup::new("history", "History").buttons((0..3).map(|id| {
                let log = log.clone();
                Button::new(id, "Step").on_click(move |_, _, _| log.borrow_mut().push(id))
            }))
        });
        press(cx, "tab enter tab enter tab enter");
        assert_eq!(*clicks.borrow(), [0, 1, 2]);
    }
}
