use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{CopyButton, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child("cargo add ruxtui")
            .child(CopyButton::new("copy", "cargo add ruxtui").size(ControlSize::Sm))
    }
}
