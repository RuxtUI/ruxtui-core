use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Field, Input, Sheet};

pub struct Example {
    open: bool,
    name: Entity<Input>,
    email: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            name: cx.new(|cx| Input::new("Name", cx).default_value("Ana Souza")),
            email: cx.new(|cx| Input::new("Email", cx).default_value("ana@example.com")),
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
                Sheet::new("profile", "Edit profile")
                    .description("Changes are visible to your team.")
                    .open(self.open)
                    .on_close(move |_, cx| {
                        close.update(cx, |this, cx| this.set_open(false, cx)).ok();
                    })
                    .child(
                        Field::new("name", "Name")
                            .target(self.name.focus_handle(cx))
                            .child(self.name.clone()),
                    )
                    .child(
                        Field::new("email", "Email")
                            .target(self.email.focus_handle(cx))
                            .child(self.email.clone()),
                    )
                    .action(
                        Button::new("save", "Save changes")
                            .on_click(cx.listener(|this, _, _, cx| this.set_open(false, cx))),
                    )
                    .action(
                        Button::new("cancel", "Cancel")
                            .variant(ButtonVariant::Outline)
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
        cx.simulate_keystrokes("tab");
        for steps_from_the_first_field in [2, 3] {
            activate(cx, 0);
            assert!(is_open(cx));
            activate(cx, steps_from_the_first_field);
            assert!(!is_open(cx));
        }
        activate(cx, 0);
        cx.simulate_keystrokes("escape");
        assert!(!is_open(cx));
    }
}
