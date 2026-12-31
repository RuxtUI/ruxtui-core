use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, rgb, size};
use ruxtui::{Button, Toast, ToolWindow};

const COLORS: [(&str, u32); 6] = [
    ("coral", 0xF15322),
    ("amber", 0xF59E0B),
    ("green", 0x16A34A),
    ("ocean", 0x0284C7),
    ("violet", 0x7C3AED),
    ("graphite", 0x404040),
];

struct Palette;

impl Render for Palette {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().gap_3().p_4().children(
            COLORS.map(|(name, color)| div().id(name).size_12().rounded_lg().bg(rgb(color))),
        )
    }
}

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Button::new("open-palette", "Open the palette").on_click(|_, window, cx| {
            let opening = ToolWindow::new("palette", "Colors")
                .size(size(px(212.), px(180.)))
                .open(window, cx, |_, _| Palette);
            window
                .spawn(cx, async move |cx| {
                    if opening.await.is_err() {
                        let toast = Toast::new("The palette needs a desktop app");
                        // Only fails if the window has just been closed.
                        let _ = cx.update(|window, cx| toast.show(window, cx));
                    }
                })
                .detach();
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_the_palette(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |_| Example);
        activate(cx, 1);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 2);
    }
}
