use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Rating, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Rating::new("comfort", "Comfort")
                    .value(4.5)
                    .size(ControlSize::Sm),
            )
            .child(Rating::new("quality", "Quality").value(3.7))
            .child(
                Rating::new("overall", "Overall")
                    .value(4.)
                    .size(ControlSize::Lg),
            )
    }
}
