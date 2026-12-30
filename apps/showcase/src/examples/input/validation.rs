use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Input, InputChange, Label};

pub struct Example {
    email: Entity<Input>,
    invalid: bool,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| {
            Input::new("Email", cx)
                .default_value("ana.example.com")
                .invalid(true)
        });
        let subscription = cx.subscribe(&email, |this, email, event, cx| {
            if let InputChange::Change(value) = event {
                this.invalid = !value.contains('@');
                email.update(cx, |email, cx| email.set_invalid(this.invalid, cx));
                cx.notify();
            }
        });
        Self {
            email,
            invalid: true,
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let (message, color) = if self.invalid {
            ("Add an @ to the address", colors.destructive)
        } else {
            ("Looks good", colors.muted_foreground)
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .max_w(px(320.))
            .child(Label::new("Email"))
            .child(self.email.clone())
            .child(div().text_color(color).child(message))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn validates_while_typing(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab end");
        cx.simulate_input("@");
        assert!(!example.read_with(cx, |example, _| example.invalid));
        cx.simulate_keystrokes("backspace");
        assert!(example.read_with(cx, |example, _| example.invalid));
    }
}
