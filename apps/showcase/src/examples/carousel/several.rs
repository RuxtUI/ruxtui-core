use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Carousel};

#[derive(Default)]
pub struct Example {
    current: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fill, radius) = (theme.colors.muted, theme.radius);
        let slides = (1..=6).map(move |number| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(110.))
                .rounded(radius)
                .bg(fill)
                .child(number.to_string())
        });
        div().w_full().max_w(px(520.)).child(
            Carousel::new("several", "Pages")
                .slides(slides)
                .visible(3)
                .current(self.current)
                .on_change(cx.listener(|this, index: &usize, _, cx| {
                    this.current = *index;
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn stops_with_the_last_three_on_screen(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right right right right right");
        assert_eq!(example.read_with(cx, |example, _| example.current), 3);
    }
}
