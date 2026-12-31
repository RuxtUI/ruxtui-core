use gpui::{Context, IntoElement, Render, Window};
use ruxtui::Shimmer;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Shimmer::new("thinking", "Reading the files of the project...")
    }
}
