use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Paragraph, ParagraphVariant, TextList};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Paragraph::new("Lead opens a page.").variant(ParagraphVariant::Lead))
            .child(Paragraph::new("Body is the text of the page."))
            .child(Paragraph::new("Muted supports another text.").variant(ParagraphVariant::Muted))
            .child(Paragraph::new("Small is for notes.").variant(ParagraphVariant::Small))
            .child(TextList::new("list").items(["A list with dots", "For things without an order"]))
    }
}
