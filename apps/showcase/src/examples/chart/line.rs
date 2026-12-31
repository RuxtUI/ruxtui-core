use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Chart, ChartKind, ChartSeries};

const MONTHS: [&str; 6] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).child(
            Chart::new("revenue", "Revenue by month", MONTHS)
                .kind(ChartKind::Line)
                .format(|value| format!("$ {value:.0}"))
                .series(ChartSeries::new(
                    "Revenue",
                    [4200., 5100., 4800., 6900., 7400., 8100.],
                )),
        )
    }
}
