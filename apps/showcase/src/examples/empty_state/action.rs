use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Button, ButtonVariant, EmptyState, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(440.)).child(
            EmptyState::new("No projects yet")
                .description("Create the first one, or import a folder you already have.")
                .icon(IconName::FolderOpen)
                .border_1()
                .border_dashed()
                .child(Button::new("create", "Create project"))
                .child(Button::new("import", "Import").variant(ButtonVariant::Outline)),
        )
    }
}
