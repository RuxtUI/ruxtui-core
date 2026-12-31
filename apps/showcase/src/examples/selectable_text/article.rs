use gpui::{Context, IntoElement, Render, Window, prelude::*, px};
use ruxtui::{
    CodeBlock, Heading, HeadingLevel, Markdown, Paragraph, ParagraphVariant, SelectionArea,
};

const DETAILS: &str = "\
- The search ignores **accents**
- `Ctrl+P` opens any file
- Read [how it works](https://ruxtui.com/docs)";

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        SelectionArea::new("notes", "Release notes")
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .max_w(px(520.))
            .child(Heading::new("title", "Version 1.4").level(HeadingLevel::Three))
            .child(
                Paragraph::new("Opens large files three times faster and finds them sooner.")
                    .variant(ParagraphVariant::Muted),
            )
            .child(Markdown::new("details", DETAILS))
            .child(CodeBlock::new("install", "notes update\nnotes --version").title("Terminal"))
    }
}
