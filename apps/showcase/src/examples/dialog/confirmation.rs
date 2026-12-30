use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Dialog, IconName};

#[derive(Default)]
pub struct Example {
    open: bool,
    deleted: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.weak_entity();
        let label = if self.deleted {
            "Project deleted"
        } else {
            "Delete project"
        };

        div()
            .child(
                Button::new("ask", label)
                    .icon(IconName::Trash)
                    .variant(ButtonVariant::Destructive)
                    .disabled(self.deleted)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open = true;
                        cx.notify();
                    })),
            )
            .child(
                Dialog::new("delete", "Delete this project?")
                    .description("Its deployments stop at once. This cannot be undone.")
                    .open(self.open)
                    .on_close(move |_, cx| {
                        close
                            .update(cx, |this, cx| {
                                this.open = false;
                                cx.notify();
                            })
                            .ok();
                    })
                    .action(
                        Button::new("keep", "Keep project")
                            .variant(ButtonVariant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open = false;
                                cx.notify();
                            })),
                    )
                    .action(
                        Button::new("delete", "Delete")
                            .variant(ButtonVariant::Destructive)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open = false;
                                this.deleted = true;
                                cx.notify();
                            })),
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
    fn deletes_only_after_confirming(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        let state = |cx: &mut gpui::VisualTestContext| {
            example.read_with(cx, |example, _| (example.open, example.deleted))
        };
        activate(cx, 1);
        assert_eq!(state(cx), (true, false));
        activate(cx, 0);
        assert_eq!(state(cx), (false, false));
        activate(cx, 0);
        cx.simulate_keystrokes("escape");
        assert_eq!(state(cx), (false, false));
        activate(cx, 0);
        activate(cx, 1);
        assert_eq!(state(cx), (false, true));
    }
}
