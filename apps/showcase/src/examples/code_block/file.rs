use std::ops::Range;

use gpui::{Context, HighlightStyle, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, CodeBlock};

const CODE: &str = r#"/// Adds the items of a cart.
fn total(items: &[Item]) -> f64 {
    let sum: f64 = items.iter().map(|item| item.price).sum();
    println!("{} items", items.len());
    sum
}"#;

/// Finds a few words. An application would use a highlighter that knows the language.
fn find(word: &str) -> impl Iterator<Item = Range<usize>> {
    CODE.match_indices(word)
        .map(|(start, word)| start..start + word.len())
}

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let comment = HighlightStyle::color(colors.muted_foreground);
        let keyword = HighlightStyle::color(colors.info);
        let string = HighlightStyle::color(colors.success);
        let mut highlights: Vec<_> = find("/// Adds the items of a cart.")
            .map(|part| (part, comment))
            .chain(find("fn ").chain(find("let ")).map(|part| (part, keyword)))
            .chain(find("\"{} items\"").map(|part| (part, string)))
            .collect();
        highlights.sort_by_key(|(part, _)| part.start);
        div().w_full().max_w(px(520.)).child(
            CodeBlock::new("cart", CODE)
                .title("cart.rs")
                .line_numbers(12)
                .highlights(highlights),
        )
    }
}
