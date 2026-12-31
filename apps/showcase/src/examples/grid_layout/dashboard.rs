use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{
    GridArea, GridLayout, GridPanel, Progress,
    tokens::{TextToken as _, text, weight},
};

pub struct Example {
    areas: Vec<GridArea>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            areas: vec![
                GridArea::new(0, 0, 4, 2),
                GridArea::new(4, 0, 4, 2),
                GridArea::new(8, 0, 4, 2),
                GridArea::new(0, 2, 7, 2),
                GridArea::new(7, 2, 5, 2),
            ],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let number = |value: &'static str| {
            div()
                .text_token(text::DISPLAY)
                .font_weight(weight::SEMIBOLD)
                .child(value)
        };
        let view = cx.entity();
        let mut areas = self.areas.iter().copied();
        let mut panel = |id: &'static str, title: &'static str| {
            GridPanel::new(id, title, areas.next().unwrap()).min_size(3, 2)
        };
        GridLayout::new("dashboard", "Dashboard")
            .panels([
                panel("sales", "Sales").child(number("$ 12,400")),
                panel("orders", "Orders").child(number("84")),
                panel("visits", "Visits").child(number("3,120")),
                panel("goal", "Goal of the month").child(Progress::new("goal", "Sold").value(62.)),
                panel("notes", "Notes").child("Call the new suppliers on Monday."),
            ])
            .on_change(move |areas, _, cx| {
                view.update(cx, |this, cx| {
                    this.areas = areas.to_vec();
                    cx.notify();
                });
            })
    }
}
