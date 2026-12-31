use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, SelectableText, tokens::text};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let row = |name: &'static str, value: &'static str| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(div().text_color(colors.muted_foreground).child(name))
                .child(SelectableText::new(name, value))
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(360.))
            .text_size(text::BASE.size)
            .child(row("Order", "4021-B"))
            .child(row("Tracking code", "RX 8840 1973 BR"))
            .child(row("Support", "help@example.com"))
    }
}
