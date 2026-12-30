use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().justify_center().gap_2().children([
            Button::new("primary", "Primary"),
            Button::new("secondary", "Secondary").variant(ButtonVariant::Secondary),
            Button::new("outline", "Outline").variant(ButtonVariant::Outline),
            Button::new("ghost", "Ghost").variant(ButtonVariant::Ghost),
            Button::new("destructive", "Destructive").variant(ButtonVariant::Destructive),
            Button::new("link", "Link").variant(ButtonVariant::Link),
        ])
    }
}
