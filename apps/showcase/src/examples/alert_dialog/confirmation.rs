use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{AlertDialog, Button, ButtonVariant};

#[derive(Default)]
pub struct Example {
    asking: bool,
    published: bool,
}

impl Example {
    fn answer(&mut self, publish: bool, cx: &mut Context<Self>) {
        self.asking = false;
        self.published = publish;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (cancel, confirm) = (cx.weak_entity(), cx.weak_entity());
        let label = if self.published {
            "Published"
        } else {
            "Publish"
        };

        div()
            .child(
                Button::new("ask", label)
                    .variant(ButtonVariant::Outline)
                    .disabled(self.published)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.asking = true;
                        cx.notify();
                    })),
            )
            .child(
                AlertDialog::new("publish", "Publish this page?")
                    .description("Anyone with the link can read it.")
                    .confirm_label("Publish")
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
    fn publishes_only_after_confirming(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        let published = |cx: &mut gpui::VisualTestContext| {
            example.read_with(cx, |example, _| example.published)
        };
        activate(cx, 1);
        activate(cx, 0);
        assert!(!published(cx));
        activate(cx, 0);
        activate(cx, 1);
        assert!(published(cx));
    }
}
