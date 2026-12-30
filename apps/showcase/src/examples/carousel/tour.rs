use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Card, Carousel, Icon, IconName};

const NEWS: [(IconName, &str, &str); 4] = [
    (
        IconName::Command,
        "Command list",
        "Run anything from the keyboard.",
    ),
    (
        IconName::PanelLeft,
        "Side panel",
        "Your projects, always at hand.",
    ),
    (
        IconName::Palette,
        "Themes",
        "Pick a color and a font for the application.",
    ),
    (
        IconName::RefreshCw,
        "Updates",
        "New versions install when you close the window.",
    ),
];

#[derive(Default)]
pub struct Example {
    current: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().colors.muted_foreground;
        let slides = NEWS.map(|(icon, title, text)| {
            Card::new().child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .h(px(150.))
                    .text_center()
                    .child(Icon::new(icon))
                    .child(title)
                    .child(div().text_color(muted).child(text)),
            )
        });
        div().w_full().max_w(px(440.)).child(
            Carousel::new("tour", "What is new")
                .slides(slides)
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
    fn moves_through_the_news(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right right left");
        assert_eq!(example.read_with(cx, |example, _| example.current), 1);
    }
}
