use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{Button, ButtonVariant, Toast};

#[derive(Default)]
pub struct Example {
    archived: bool,
}

impl Example {
    fn archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.archived = true;
        cx.notify();
        Toast::new("Project archived")
            .description("It no longer appears in the list.")
            .action(
                "Undo",
                cx.listener(|this, _, _, cx| {
                    this.archived = false;
                    cx.notify();
                }),
            )
            .show(window, cx);
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.archived {
            "Archived"
        } else {
            "Archive project"
        };
        Button::new("archive", label)
            .variant(ButtonVariant::Outline)
            .disabled(self.archived)
            .on_click(cx.listener(|this, _, window, cx| this.archive(window, cx)))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn undo_brings_the_project_back(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.archived));
        activate(cx, 1);
        assert!(!example.read_with(cx, |example, _| example.archived));
    }
}
