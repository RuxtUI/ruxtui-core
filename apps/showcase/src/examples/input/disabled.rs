use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Input, Label};

pub struct Example {
    workspace: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            workspace: cx.new(|cx| {
                Input::new("Workspace", cx)
                    .default_value("ruxtui")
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
            .gap_2()
            .w_full()
            .max_w(px(320.))
            .child(Label::new("Workspace").disabled(true))
            .child(self.workspace.clone())
    }
}
