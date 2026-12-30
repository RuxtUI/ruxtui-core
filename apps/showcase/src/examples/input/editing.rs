use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Input, InputChange, Label};

pub struct Example {
    name: Entity<Input>,
    status: String,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| Input::new("Project name", cx).placeholder("my-app"));
        let subscription = cx.subscribe(&name, |this, name, event, cx| {
            this.status = match event {
                InputChange::Change(value) => format!("{} characters", value.chars().count()),
                InputChange::Submit => format!("Submitted “{}”", name.read(cx).value()),
            };
            cx.notify();
        });
        Self {
            name,
            status: "Press Enter to submit".into(),
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .max_w(px(320.))
            .child(Label::new("Project name"))
            .child(self.name.clone())
            .child(
                div()
                    .text_color(cx.theme().colors.muted_foreground)
                    .child(self.status.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn reports_changes_and_submission(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        let status = |cx: &mut gpui::VisualTestContext| {
            example.read_with(cx, |example, _| example.status.clone())
        };
        cx.simulate_keystrokes("tab");
        cx.simulate_input("demo");
        assert_eq!(status(cx), "4 characters");
        cx.simulate_keystrokes("enter");
        assert_eq!(status(cx), "Submitted “demo”");
    }
}
