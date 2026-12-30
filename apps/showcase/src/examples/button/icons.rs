use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().justify_center().gap_2().children([
            Button::new("new", "New branch").icon(IconName::GitBranch),
            Button::new("next", "Continue")
                .trailing_icon(IconName::ArrowRight)
                .variant(ButtonVariant::Outline),
            Button::new("delete", "Delete")
                .icon(IconName::Trash)
                .variant(ButtonVariant::Destructive),
            Button::icon_only("up", "Scroll up", IconName::ArrowUp).variant(ButtonVariant::Outline),
        ])
    }
}
