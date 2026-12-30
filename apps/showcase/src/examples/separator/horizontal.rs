use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Separator};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .max_w(px(320.))
            .child("RuxtUI")
            .child(
                div()
                    .text_color(cx.theme().colors.muted_foreground)
                    .child("Interface components for GPUI."),
            )
            .child(Separator::horizontal().my_4())
            .child("Written in Rust.")
    }
}
