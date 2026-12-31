use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Code, Heading, HeadingLevel, Paragraph, ParagraphVariant, TextList};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .max_w(px(520.))
            .child(Heading::new("title", "Keyboard first").level(HeadingLevel::One))
            .child(
                Paragraph::new("Everything in the application works without a mouse.")
                    .variant(ParagraphVariant::Lead),
            )
            .child(Heading::new("start", "How to start").mt_4())
            .child(Paragraph::new(
                "Open the list of commands and type what you want to do. The list learns \
                 which commands you use the most.",
            ))
            .child(TextList::new("steps").ordered(true).items([
                "Press the shortcut of the list of commands",
                "Type a few letters of the command",
                "Press Enter to run it",
            ]))
            .child(
                Paragraph::new("The best interface is the one you do not have to look for.")
                    .variant(ParagraphVariant::Quote),
            )
            .child(Heading::new("terminal", "In the terminal").level(HeadingLevel::Three))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child("Run")
                    .child(Code::new("notes --help"))
                    .child("to see every option."),
            )
    }
}
