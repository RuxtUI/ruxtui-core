use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_center().gap_2().children([
            Button::new("small", "Small").size(ControlSize::Sm),
            Button::new("medium", "Medium"),
            Button::new("large", "Large").size(ControlSize::Lg),
        ])
    }
}
