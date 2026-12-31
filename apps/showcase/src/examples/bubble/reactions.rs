use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, rems};
use ruxtui::{Bubble, BubbleVariant, Icon, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().items_start().w(px(360.)).child(
            Bubble::new("The new version is out. Thank you all for the help!")
                .variant(BubbleVariant::Secondary)
                .reactions(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .child(Icon::new(IconName::ThumbsUp).size(rems(0.75)))
                        .child("3"),
                ),
        )
    }
}
