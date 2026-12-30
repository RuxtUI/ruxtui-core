use gpui::{Context, IntoElement, Render, Window};
use ruxtui::RadioGroup;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        RadioGroup::new("plan", "Plan")
            .options(["Monthly", "Yearly"])
            .selected(Some(1))
            .disabled(true)
    }
}
