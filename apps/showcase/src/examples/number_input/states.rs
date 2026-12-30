use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Field, NumberInput};

pub struct Example {
    opacity: Entity<NumberInput>,
    port: Entity<NumberInput>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            opacity: cx.new(|cx| {
                NumberInput::new("Opacity", cx)
                    .range(0., 1.)
                    .step(0.1)
                    .default_value(1.)
            }),
            port: cx.new(|cx| {
                NumberInput::new("Port", cx)
                    .default_value(8080.)
                    .disabled(true)
            }),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(240.))
            .child(
                Field::new("opacity", "Opacity")
                    .description("From 0 to 1, in steps of 0.1.")
                    .child(self.opacity.clone()),
            )
            .child(
                Field::new("port", "Port")
                    .disabled(true)
                    .child(self.port.clone()),
            )
    }
}
