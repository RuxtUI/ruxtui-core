use gpui::{Context, Hsla, IntoElement, Render, Window, div, prelude::*, px, rgba};
use ruxtui::ColorPicker;

pub struct Example {
    highlight: Hsla,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            highlight: rgba(0x0284C780).into(),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(280.)).child(
            ColorPicker::new("highlight", "Highlight color")
                .value(self.highlight)
                .opacity(true)
                .on_change(cx.listener(|this, color: &Hsla, _, cx| {
                    this.highlight = *color;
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
    fn the_color_can_become_opaque(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab enter tab tab end");
        assert_eq!(example.read_with(cx, |example, _| example.highlight.a), 1.);
    }
}
