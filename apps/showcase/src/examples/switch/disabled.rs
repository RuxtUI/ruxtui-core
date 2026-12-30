use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::Switch;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_3().children([
            Switch::new("sso", "Single sign-on")
                .checked(true)
                .disabled(true),
            Switch::new("logs", "Share usage data").disabled(true),
        ])
    }
}
