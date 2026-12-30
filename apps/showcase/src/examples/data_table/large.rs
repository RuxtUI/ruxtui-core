use std::collections::BTreeSet;

use gpui::{Context, IntoElement, Pixels, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, DataTable, DataTableColumn};

#[derive(Default)]
pub struct Example {
    selected: BTreeSet<usize>,
    opened: Option<usize>,
    widths: [Option<Pixels>; 3],
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = [
            DataTableColumn::new("Request").min_width(px(160.)),
            DataTableColumn::new("Status").width(px(100.)),
            DataTableColumn::new("Time").width(px(100.)).align_end(),
        ];
        let mut table =
            DataTable::new(
                "requests",
                "Requests",
                10_000,
                |row, column, _, _| match column {
                    0 => format!("GET /orders/{}", row + 1),
                    1 if row % 7 == 3 => "404".into(),
                    1 => "200".into(),
                    _ => format!("{} ms", (row * 53) % 400 + 8),
                },
            );
        for (mut column, width) in columns.into_iter().zip(self.widths) {
            if let Some(width) = width {
                column = column.width(width);
            }
            table = table.column(column);
        }

        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        let status = match self.opened {
            Some(row) => format!("Opened request {}", row + 1),
            None => "Press Enter or double click to open".into(),
        };
        div()
            .w_full()
            .max_w(px(640.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                table
                    .selected(self.selected.clone())
                    .on_selection_change(cx.listener(|this, selected: &BTreeSet<usize>, _, cx| {
                        this.selected = selected.clone();
                        cx.notify();
                    }))
                    .on_activate(cx.listener(|this, row: &usize, _, cx| {
                        this.opened = Some(*row);
                        cx.notify();
                    }))
                    .on_resize(
                        cx.listener(|this, (column, width): &(usize, Pixels), _, cx| {
                            this.widths[*column] = Some(*width);
                            cx.notify();
                        }),
                    )
                    .h(px(280.))
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
            .child(status)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_keyboard_selects_opens_and_resizes(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab secondary-end space enter secondary-home up shift-right");
        example.read_with(cx, |example, _| {
            assert_eq!(example.selected, BTreeSet::from([9_999]));
            assert_eq!(example.opened, Some(9_999));
            assert!(example.widths[0].is_some());
        });
    }
}
