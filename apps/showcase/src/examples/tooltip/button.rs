use gpui::{Context, IntoElement, Render, Window, prelude::*};
use ruxtui::{Button, ButtonVariant, Tooltip};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tooltip::new("publish-tip", "Makes the page public")
            .child(Button::new("publish", "Publish").variant(ButtonVariant::Outline))
    }
}
