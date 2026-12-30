use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().gap_2().children([
            Button::new("save", "Save").disabled(true),
            Button::new("cancel", "Cancel")
                .variant(ButtonVariant::Outline)
                .disabled(true),
        ])
    }
}
