use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Input, tokens::ControlSize};

pub struct Example {
    inputs: [Entity<Input>; 3],
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let inputs = [
            ("Small", ControlSize::Sm),
            ("Medium", ControlSize::Md),
            ("Large", ControlSize::Lg),
        ]
        .map(|(label, size)| cx.new(|cx| Input::new(label, cx).placeholder(label).size(size)));
        Self { inputs }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(320.))
            .children(self.inputs.clone())
    }
}
