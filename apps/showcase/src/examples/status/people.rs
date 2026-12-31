use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Status, StatusVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().gap_6().children([
            Status::new("Online").variant(StatusVariant::Success),
            Status::new("Away").variant(StatusVariant::Warning),
            Status::new("Busy").variant(StatusVariant::Destructive),
            Status::new("Offline"),
        ])
    }
}
