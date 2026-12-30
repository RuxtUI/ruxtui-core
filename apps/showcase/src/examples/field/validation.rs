use gpui::{
    Context, Entity, Focusable, IntoElement, Render, Subscription, Window, div, prelude::*, px,
};
use ruxtui::{Field, Input, InputChange};

pub struct Example {
    email: Entity<Input>,
    invalid: bool,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| Input::new("Email", cx).placeholder("m@example.com"));
        let subscription = cx.subscribe(&email, |this, email, event, cx| {
            if let InputChange::Change(value) = event {
                this.invalid = !value.is_empty() && !value.contains('@');
                email.update(cx, |email, cx| email.set_invalid(this.invalid, cx));
                cx.notify();
            }
        });
        Self {
            email,
            invalid: false,
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(320.)).child(
            Field::new("email", "Email")
                .target(self.email.focus_handle(cx))
                .description("We only use it to sign you in.")
                .error(self.invalid.then_some("Add an @ to the address"))
                .child(self.email.clone()),
        )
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
        cx.simulate_keystrokes("tab");
        cx.simulate_input("ana");
        assert!(example.read_with(cx, |example, _| example.invalid));
        cx.simulate_input("@");
        assert!(!example.read_with(cx, |example, _| example.invalid));
    }
}
