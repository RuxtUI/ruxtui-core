use gpui::{Context, Entity, Focusable, IntoElement, Render, Subscription, Window, prelude::*};
use ruxtui::{Field, InputOtp, InputOtpChange};

const RIGHT_CODE: &str = "123456";

pub struct Example {
    code: Entity<InputOtp>,
    error: Option<&'static str>,
    verified: bool,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| InputOtp::new("Verification code", 6, cx).groups([3, 3]));
        let subscription = cx.subscribe(&code, |this, code, event, cx| {
            this.verified = matches!(event, InputOtpChange::Complete(code) if code == RIGHT_CODE);
            let is_wrong = matches!(event, InputOtpChange::Complete(_)) && !this.verified;
            this.error = is_wrong.then_some("This code is not right. Try 123456.");
            code.update(cx, |code, cx| code.set_invalid(is_wrong, cx));
            cx.notify();
        });
        Self {
            code,
            error: None,
            verified: false,
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Field::new("code", "Verification code")
            .target(self.code.focus_handle(cx))
            .description(if self.verified {
                "Verified."
            } else {
                "Enter the 6 digits we sent you."
            })
            .error(self.error)
            .child(self.code.clone())
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn a_full_code_is_checked(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("123455");
        assert!(example.read_with(cx, |example, _| example.error.is_some()));
        cx.simulate_keystrokes("backspace");
        assert!(example.read_with(cx, |example, _| example.error.is_none()));
        cx.simulate_input("6");
        assert!(example.read_with(cx, |example, _| example.verified));
    }
}
