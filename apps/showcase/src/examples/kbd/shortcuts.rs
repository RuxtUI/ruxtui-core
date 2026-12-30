use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::Kbd;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_center().gap_6().children([
            Kbd::new("Esc"),
            Kbd::shortcut("secondary-k"),
            Kbd::shortcut("secondary-shift-p"),
        ])
    }
}
