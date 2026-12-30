use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::Separator;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_4()
            .child("Docs")
            .child(Separator::vertical())
            .child("Components")
            .child(Separator::vertical())
            .child("Source")
    }
}
