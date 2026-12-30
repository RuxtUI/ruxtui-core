use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant};

#[derive(Default)]
pub struct Example {
    saving: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("save", if self.saving { "Saving" } else { "Save" })
                    .loading(self.saving)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.saving = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("cancel", "Cancel")
                    .variant(ButtonVariant::Outline)
                    .disabled(!self.saving)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.saving = false;
                        cx.notify();
                    })),
            )
    }
}
