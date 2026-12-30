use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Dialog, Input, Label};

pub struct Example {
    open: bool,
    name: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            name: cx.new(|cx| Input::new("Name", cx).default_value("Ana Souza")),
        }
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.weak_entity();

        div()
            .child(
                Button::new("edit", "Edit profile")
                    .variant(ButtonVariant::Outline)
                    .on_click(cx.listener(|this, _, _, cx| this.set_open(true, cx))),
            )
            .child(
                Dialog::new("profile", "Edit profile")
                    .description("Changes are visible to your team.")
                    .open(self.open)
                    .on_close(move |_, cx| {
                        close.update(cx, |this, cx| this.set_open(false, cx)).ok();
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(Label::new("Name").target(self.name.focus_handle(cx)))
                            .child(self.name.clone()),
                    )
                    .action(
                        Button::new("cancel", "Cancel")
                            .variant(ButtonVariant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| this.set_open(false, cx))),
                    )
                    .action(
                        Button::new("save", "Save changes")
                            .on_click(cx.listener(|this, _, _, cx| this.set_open(false, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_and_closes(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        let is_open =
            |cx: &mut gpui::VisualTestContext| example.read_with(cx, |example, _| example.open);
        for (close_with, steps_from_the_field) in [("cancel", 1), ("save", 2)] {
            activate(cx, if close_with == "cancel" { 1 } else { 0 });
            assert!(is_open(cx));
            activate(cx, steps_from_the_field);
            assert!(!is_open(cx), "{close_with}");
        }
        activate(cx, 0);
        cx.simulate_keystrokes("escape");
        assert!(!is_open(cx));
    }
}
