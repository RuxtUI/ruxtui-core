use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Field, InputOtp};

pub struct Example {
    recovery: Entity<InputOtp>,
    sent: Entity<InputOtp>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            recovery: cx.new(|cx| {
                InputOtp::new("Recovery code", 8, cx)
                    .groups([4, 4])
                    .alphanumeric(true)
            }),
            sent: cx.new(|cx| InputOtp::new("Code sent by SMS", 4, cx).disabled(true)),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(Field::new("recovery", "Recovery code").child(self.recovery.clone()))
            .child(
                Field::new("sent", "Code sent by SMS")
                    .disabled(true)
                    .child(self.sent.clone()),
            )
    }
}
