use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, VirtualList};

#[derive(Default)]
pub struct Example {
    selected: Option<usize>,
    opened: Option<usize>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        let status = match self.opened {
            Some(index) => format!("Opened invoice {}", index + 1),
            None => "Press Enter or double click to open".into(),
        };
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                VirtualList::new("invoices", "Invoices", 10_000, |index, _, _| name(index))
                    .row_label(|index, _| name(index))
                    .selected(self.selected)
                    .on_change(cx.listener(|this, index: &usize, _, cx| {
                        this.selected = Some(*index);
                        cx.notify();
                    }))
                    .on_activate(cx.listener(|this, index: &usize, _, cx| {
                        this.opened = Some(*index);
                        cx.notify();
                    }))
                    .h(px(240.))
                    .p_1()
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
            .child(status)
    }
}

fn name(index: usize) -> String {
    format!("Invoice {}", index + 1)
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_keyboard_selects_and_opens(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab end enter");
        assert_eq!(
            example.read_with(cx, |example, _| (example.selected, example.opened)),
            (Some(9_999), Some(9_999))
        );
    }
}
