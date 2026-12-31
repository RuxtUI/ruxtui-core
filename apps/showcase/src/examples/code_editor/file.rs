use gpui::{
    App, Context, Entity, HighlightStyle, IntoElement, Render, Window, div, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, CodeEditor,
    tokens::{TextToken as _, space, text},
};

const CODE: &str = r#"/// Price of everything in a cart.
fn total(items: &[Item]) -> f64 {
    let mut sum = 0.0;
    for item in items {
        sum += item.price;
    }
    // No shipping over 100.
    if sum < 100.0 {
        sum += 12.0;
    }
    println!("{} items", items.len());
    sum
}
"#;

const KEYWORDS: [&str; 7] = ["fn", "let", "mut", "for", "in", "if", "else"];

/// Colors words, comments and strings. An application would use a highlighter that knows
/// the language.
fn highlight(code: &str, cx: &App) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let colors = &cx.theme().colors;
    let mut parts = Vec::new();
    let mut at = 0;
    while let Some(first) = code[at..].chars().next() {
        let rest = &code[at..];
        let (length, color) = if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            (end, Some(colors.muted_foreground))
        } else if first == '"' {
            let end = rest[1..].find('"').map_or(rest.len(), |end| end + 2);
            (end, Some(colors.success))
        } else if first.is_alphanumeric() {
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let color = if KEYWORDS.contains(&&rest[..end]) {
                Some(colors.info)
            } else {
                first.is_numeric().then_some(colors.warning)
            };
            (end, color)
        } else {
            (first.len_utf8(), None)
        };
        if let Some(color) = color {
            parts.push((at..at + length, HighlightStyle::color(color)));
        }
        at += length;
    }
    parts
}

pub struct Example {
    editor: Entity<CodeEditor>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            CodeEditor::new("cart.rs", cx)
                .default_value(CODE)
                .line_comment("//")
                .highlighter(highlight)
        });
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        Self { editor }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (line, column) = self.editor.read(cx).caret();
        let theme = cx.theme();
        let colors = &theme.colors;
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(560.))
            .h(px(300.))
            .rounded(theme.radius)
            .border_1()
            .border_color(colors.border)
            .child(div().flex_1().min_h_0().child(self.editor.clone()))
            .child(
                div()
                    .px(space::MD)
                    .py(space::XS)
                    .border_t_1()
                    .border_color(colors.border)
                    .text_token(text::XS)
                    .text_color(colors.muted_foreground)
                    .child(format!("Line {line}, column {column}")),
            )
    }
}
