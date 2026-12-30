use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Bubble, BubbleVariant, CopyButton, Message, tokens::ControlSize};

const ANSWER: &str = "Open the settings, choose Storage and press Clean. It removes the \
    files that no project uses and keeps the ones you opened in the last 30 days.";

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_6()
            .w(px(420.))
            .child(
                Message::new("prompt", "You")
                    .outgoing(true)
                    .bubble(Bubble::new("How do I free some space?")),
            )
            .child(
                Message::new("answer", "Assistant")
                    .bubble(Bubble::new(ANSWER).variant(BubbleVariant::Ghost))
                    .footer(CopyButton::new("copy-answer", ANSWER).size(ControlSize::Sm)),
            )
    }
}
