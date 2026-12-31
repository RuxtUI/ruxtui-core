use gpui::{Context, FontWeight, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, PieChart};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(360.)).child(
            PieChart::new("ring", "Visitors by browser")
                .slice("Chrome", 275.)
                .slice("Safari", 200.)
                .slice("Firefox", 187.)
                .slice("Edge", 173.)
                .slice("Other", 90.)
                .center(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(
                            div()
                                .text_2xl()
                                .line_height(px(32.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("925"),
                        )
                        .child(
                            div()
                                .text_color(cx.theme().colors.muted_foreground)
                                .child("visitors"),
                        ),
                ),
        )
    }
}
