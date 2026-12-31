use gpui::{Context, Hsla, IntoElement, Render, Window, div, prelude::*, px, rgb};
use ruxtui::{ColorPicker, Field};

const COLORS: [(&str, u32); 6] = [
    ("Coral", 0xF15322),
    ("Amber", 0xF59E0B),
    ("Green", 0x16A34A),
    ("Ocean", 0x0284C7),
    ("Violet", 0x7C3AED),
    ("Graphite", 0x404040),
];

pub struct Example {
    accent: Hsla,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            accent: rgb(0xF15322).into(),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(280.)).child(
            Field::new("accent-field", "Accent color")
                .description("Used in buttons and links.")
                .child(
                    ColorPicker::new("accent", "Accent color")
                        .value(self.accent)
                        .swatches(COLORS.map(|(name, color)| (name, rgb(color))))
                        .on_change(cx.listener(|this, color: &Hsla, _, cx| {
                            this.accent = *color;
                            cx.notify();
                        })),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn picks_a_darker_color(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab enter pagedown");
        let accent = example.read_with(cx, |example, _| example.accent);
        assert!(accent.l < Hsla::from(rgb(0xF15322)).l);
    }
}
