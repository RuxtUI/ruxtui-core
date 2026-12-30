use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Slider;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .max_w(px(320.))
            .child(Slider::new("zoom", "Zoom").value(60.).disabled(true))
    }
}
