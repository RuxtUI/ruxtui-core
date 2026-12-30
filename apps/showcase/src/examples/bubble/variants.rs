use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Bubble, BubbleVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let variants = [
            ("What the user of the app wrote", BubbleVariant::Default),
            ("What the others wrote", BubbleVariant::Secondary),
            ("With a soft tone of the theme", BubbleVariant::Tinted),
            ("With an outline", BubbleVariant::Outline),
            ("This one was not sent", BubbleVariant::Destructive),
            ("Without a bubble", BubbleVariant::Ghost),
        ];
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .w(px(360.))
            .children(variants.map(|(text, variant)| Bubble::new(text).variant(variant)))
    }
}
