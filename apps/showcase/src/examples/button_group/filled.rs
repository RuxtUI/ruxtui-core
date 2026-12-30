use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{Button, ButtonGroup, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("merge", "Merge").buttons([
            Button::new("squash", "Squash and merge"),
            Button::icon_only("options", "Merge options", IconName::ChevronDown),
        ])
    }
}
