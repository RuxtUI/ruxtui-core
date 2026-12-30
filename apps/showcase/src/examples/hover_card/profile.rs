use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{ActiveTheme, Avatar, HoverCard, Link};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().colors.muted_foreground;
        let author = Link::new("author", "Ana Souza").href("https://example.com/ana");

        div().flex().flex_wrap().gap_1().child("Reviewed by").child(
            HoverCard::new("author-card", "About Ana Souza", author).child(
                div()
                    .flex()
                    .gap_3()
                    .child(Avatar::new("picture", "Ana Souza"))
                    .child(
                        div().flex_1().min_w_0().child("Ana Souza").child(
                            div()
                                .text_color(muted)
                                .child("Maintains the design system."),
                        ),
                    ),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn the_link_works_without_the_card(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |_| Example);
        activate(cx, 1);
        cx.run_until_parked();
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/ana"));
    }
}
