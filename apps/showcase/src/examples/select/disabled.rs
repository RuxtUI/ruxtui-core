use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Select;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(
            Select::new("role", "Role")
                .options(["Viewer", "Editor", "Owner"])
                .selected(Some(0))
                .disabled(true),
        )
    }
}
