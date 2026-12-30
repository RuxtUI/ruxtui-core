use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Button, ButtonVariant, VirtualList, VirtualListHandle};

#[derive(Default)]
pub struct Example {
    log: VirtualListHandle,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(
                Button::new("end", "Go to the last line")
                    .variant(ButtonVariant::Outline)
                    .on_click(cx.listener(|this, _, window, _| {
                        this.log.scroll_to(4_999, window);
                    })),
            )
            .child(
                VirtualList::new("log", "Build log", 5_000, |index, _, _| line(index))
                    .row_label(|index, _| line(index))
                    .scroll_handle(&self.log)
                    .w_full()
                    .h(px(200.))
                    .p_1()
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
    }
}

fn line(index: usize) -> String {
    format!("Line {}", index + 1)
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn the_button_scrolls_to_the_end(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |_| Example::default());
        assert!(cx.debug_bounds("ruxtui-row-4999").is_none());
        activate(cx, 1);
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-row-4999").is_some());
    }
}
