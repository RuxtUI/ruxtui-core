use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::Checkbox;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_3().children([
            Checkbox::new("audit", "Audit log")
                .checked(true)
                .disabled(true),
            Checkbox::new("beta", "Beta features").disabled(true),
        ])
    }
}
