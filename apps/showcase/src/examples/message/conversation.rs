use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Avatar, Bubble, BubbleVariant, Message};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_6()
            .w(px(420.))
            .child(
                Message::new("question", "Ana Souza")
                    .avatar(Avatar::new("ana", "Ana Souza"))
                    .header("Ana Souza")
                    .bubble(Bubble::new("Good morning!").variant(BubbleVariant::Secondary))
                    .bubble(
                        Bubble::new(
                            "Did the export of last night finish, or should I run it again?",
                        )
                        .variant(BubbleVariant::Secondary),
                    ),
            )
            .child(
                Message::new("reply", "You")
                    .outgoing(true)
                    .bubble(Bubble::new(
                        "It finished at 2 a.m. The files are in the shared folder.",
                    ))
                    .footer("Read at 09:14"),
            )
    }
}
