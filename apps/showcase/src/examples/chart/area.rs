use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Chart, ChartKind, ChartSeries};

const MONTHS: [&str; 6] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).child(
            Chart::new("area", "Visitors by month", MONTHS)
                .kind(ChartKind::Area)
                .stacked(true)
                .series(ChartSeries::new(
                    "Desktop",
                    [186., 305., 237., 173., 209., 264.],
                ))
                .series(ChartSeries::new(
                    "Mobile",
                    [80., 200., 120., 190., 130., 140.],
                )),
        )
    }
}
