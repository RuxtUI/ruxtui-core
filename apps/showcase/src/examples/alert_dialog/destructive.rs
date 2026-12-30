use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{AlertDialog, Button, ButtonVariant, IconName};

#[derive(Default)]
pub struct Example {
    asking: bool,
    deleted: bool,
}

impl Example {
    fn answer(&mut self, delete: bool, cx: &mut Context<Self>) {
        self.asking = false;
        self.deleted = delete;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (cancel, confirm) = (cx.weak_entity(), cx.weak_entity());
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
                        this.asking = true;
                        cx.notify();
                    })),
            )
            .child(
                AlertDialog::new("delete", "Delete this project?")
                    .description("Its deployments stop at once. This cannot be undone.")
                    .cancel_label("Keep project")
                    .confirm_label("Delete")
                    .destructive(true)
                    .open(self.asking)
                    .on_cancel(move |_, cx| {
                        cancel.update(cx, |this, cx| this.answer(false, cx)).ok();
                    })
                    .on_confirm(move |_, cx| {
                        confirm.update(cx, |this, cx| this.answer(true, cx)).ok();
                    }),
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
            example.read_with(cx, |example, _| (example.asking, example.deleted))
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
