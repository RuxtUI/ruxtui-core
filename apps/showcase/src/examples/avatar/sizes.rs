use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Avatar, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_center().gap_3().children([
            Avatar::new("small", "Ana Souza").size(ControlSize::Sm),
            Avatar::new("medium", "Ana Souza"),
            Avatar::new("large", "Ana Souza").size(ControlSize::Lg),
        ])
    }
}
