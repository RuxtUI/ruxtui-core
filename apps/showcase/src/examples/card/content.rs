use gpui::{Context, IntoElement, Render, Window, prelude::*, px};
use ruxtui::{Card, CardContent};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Card::new()
            .w_full()
            .max_w(px(384.))
            .child(CardContent::new().child("Backups run every night and are kept for 30 days."))
    }
}
