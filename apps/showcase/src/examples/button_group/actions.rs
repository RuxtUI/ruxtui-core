use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{Button, ButtonGroup, ButtonVariant, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("message", "Message").buttons([
            Button::new("archive", "Archive").variant(ButtonVariant::Outline),
            Button::new("report", "Report").variant(ButtonVariant::Outline),
            Button::icon_only("more", "More actions", IconName::Ellipsis)
                .variant(ButtonVariant::Outline),
        ])
    }
}
