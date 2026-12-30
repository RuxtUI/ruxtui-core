use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, IconName, Tooltip};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tools = [
            ("search", "Search", IconName::Search),
            ("branch", "New branch", IconName::GitBranch),
            ("delete", "Delete", IconName::Trash),
        ];

        div()
            .flex()
            .gap_1()
            .children(tools.map(|(id, label, icon)| {
                Tooltip::new((id, 0usize), label)
                    .child(Button::icon_only(id, label, icon).variant(ButtonVariant::Ghost))
            }))
    }
}
