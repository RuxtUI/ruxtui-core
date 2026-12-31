use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Badge, BadgeVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().gap_2().children([
            Badge::new("Primary"),
            Badge::new("Secondary").variant(BadgeVariant::Secondary),
            Badge::new("Info").variant(BadgeVariant::Info),
            Badge::new("Success").variant(BadgeVariant::Success),
            Badge::new("Warning").variant(BadgeVariant::Warning),
            Badge::new("Destructive").variant(BadgeVariant::Destructive),
            Badge::new("Outline").variant(BadgeVariant::Outline),
        ])
    }
}
