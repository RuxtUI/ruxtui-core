use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Align, Button, ButtonVariant, HoverCard, Side};

const PLACEMENTS: [(&str, Side, Align); 4] = [
    ("Top", Side::Top, Align::Center),
    ("Right", Side::Right, Align::Start),
    ("Bottom", Side::Bottom, Align::End),
    ("Left", Side::Left, Align::Center),
];

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(PLACEMENTS.map(|(label, side, align)| {
                let trigger = Button::new("open", label).variant(ButtonVariant::Outline);
                HoverCard::new(label, label, trigger)
                    .side(side)
                    .align(align)
                    .w(px(180.))
                    .child(format!("{side:?}, {align:?}"))
            }))
    }
}
