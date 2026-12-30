use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Input, Label};

pub struct Example {
    email: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            email: cx.new(|cx| Input::new("Email", cx).placeholder("m@example.com")),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .max_w(px(320.))
            .child(Label::new("Email").target(self.email.focus_handle(cx)))
            .child(self.email.clone())
    }
}
