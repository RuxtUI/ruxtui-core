use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Bubble, BubbleVariant, Button, Message, MessageScroller};

const REPLIES: [&str; 3] = [
    "I will look into it.",
    "Done. The report has the numbers of this week and of the one before, side by side.",
    "Anything else?",
];

pub struct Example {
    /// The even ones are from the user.
    messages: Vec<SharedString>,
}

impl Example {
    pub fn new(_: &mut Context<Self>) -> Self {
        let mut example = Self {
            messages: Vec::new(),
        };
        for _ in 0..3 {
            example.ask();
        }
        example
    }

    fn ask(&mut self) {
        let turn = self.messages.len() / 2;
        self.messages
            .push(format!("Question number {}", turn + 1).into());
        self.messages.push(REPLIES[turn % REPLIES.len()].into());
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let messages = self.messages.iter().enumerate().map(|(index, text)| {
            let outgoing = index % 2 == 0;
            let bubble = Bubble::new(text.clone());
            Message::new(("message", index), if outgoing { "You" } else { "Bruno" })
                .outgoing(outgoing)
                .bubble(if outgoing {
                    bubble
                } else {
                    bubble.variant(BubbleVariant::Secondary)
                })
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .w(px(420.))
            .child(
                MessageScroller::new("chat", "Chat with Bruno")
                    .w_full()
                    .h(px(280.))
                    .border_1()
                    .border_color(cx.theme().colors.border)
                    .rounded(cx.theme().radius)
                    .children(messages),
            )
            .child(
                Button::new("ask", "Ask something").on_click(cx.listener(|this, _, _, cx| {
                    this.ask();
                    cx.notify();
                })),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn a_question_brings_an_answer(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        activate(cx, 2);
        assert_eq!(
            example.read_with(cx, |example, _| example.messages.len()),
            8
        );
    }
}
