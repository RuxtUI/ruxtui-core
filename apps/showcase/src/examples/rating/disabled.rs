use gpui::{Context, IntoElement, Render, Window};
use ruxtui::Rating;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Rating::new("score", "Your score")
            .value(3.)
            .disabled(true)
            .on_change(|_, _, _| {})
    }
}
