use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::PieChart;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(360.)).child(
            PieChart::new("browsers", "Visitors by browser")
                .slice("Chrome", 275.)
                .slice("Safari", 200.)
                .slice("Firefox", 187.)
                .slice("Edge", 173.)
                .slice("Other", 90.),
        )
    }
}
