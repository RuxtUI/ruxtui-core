use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Badge, BadgeVariant, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().gap_2().children([
            Badge::new("Verified")
                .icon(IconName::CircleCheck)
                .variant(BadgeVariant::Secondary),
            Badge::new("main")
                .icon(IconName::GitBranch)
                .variant(BadgeVariant::Outline),
        ])
    }
}
