use gpui::{
    Context, Entity, Focusable, IntoElement, Render, Subscription, Window, div, prelude::*, px,
};
use ruxtui::{Field, InputChange, Textarea};

pub struct Example {
    message: Entity<Textarea>,
    status: String,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            Textarea::new("Message", cx)
                .placeholder("Type your message here.")
                .max_rows(6)
        });
        let subscription = cx.subscribe(&message, |this, message, event, cx| {
            this.status = match event {
                InputChange::Change(value) => format!("{} characters", value.chars().count()),
                InputChange::Submit => {
                    message.update(cx, |message, cx| message.set_value("", cx));
                    "Message sent".into()
                }
            };
            cx.notify();
        });
        Self {
            message,
            status: "0 characters".into(),
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(320.)).child(
            Field::new("message", "Message")
                .target(self.message.focus_handle(cx))
                .description(self.status.clone())
                .child(self.message.clone()),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn counts_characters_and_clears_after_submitting(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab h i enter");
        example.read_with(cx, |example, cx| {
            assert_eq!(example.message.read(cx).value(), "hi\n");
            assert_eq!(example.status, "3 characters");
        });
        cx.simulate_keystrokes("secondary-enter");
        example.read_with(cx, |example, cx| {
            assert_eq!(example.message.read(cx).value(), "");
            assert_eq!(example.status, "Message sent");
        });
    }
}
