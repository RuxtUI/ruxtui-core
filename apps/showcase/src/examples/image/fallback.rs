use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Image;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(320.)).child(Image::new(
            "missing",
            "A lake at sunrise",
            "missing.png",
        ))
    }
}
