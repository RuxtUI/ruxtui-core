use gpui::{
    App, Context, Entity, Focusable, FontWeight, IntoElement, Render, Window, div, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Button, ButtonVariant, Card, CardContent, Checkbox, Field, Icon, IconName, Input,
    InputOtp, InputOtpChange, Link, Separator, Toast, tokens::space,
};

const RIGHT_CODE: &str = "123456";

/// An email, then the code that arrives in it, over the rings of the brand.
pub struct SignIn {
    email: Entity<Input>,
    code: Entity<InputOtp>,
    remember: bool,
    error: Option<&'static str>,
    /// The email was accepted and the code is next.
    sent: bool,
    done: bool,
}

impl SignIn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| InputOtp::new("Code", 6, cx).groups([3, 3]));
        cx.subscribe(&code, |this, code, event, cx| {
            if let InputOtpChange::Complete(value) = event {
                this.done = value == RIGHT_CODE;
                this.error = (!this.done).then_some("This code is not right. Try 123456.");
                code.update(cx, |code, cx| code.set_invalid(!this.done, cx));
            } else {
                this.error = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            email: cx.new(|cx| Input::new("Email", cx).placeholder("ana@example.com")),
            code,
            remember: true,
            error: None,
            sent: false,
            done: false,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        self.sent = self.email.read(cx).value().contains('@');
        self.error = (!self.sent).then_some("Enter an email with an @.");
        let invalid = !self.sent;
        self.email
            .update(cx, |email, cx| email.set_invalid(invalid, cx));
        cx.notify();
    }

    fn email_step(&self, cx: &mut Context<Self>) -> CardContent {
        let line = || div().flex_1().child(Separator::horizontal());
        CardContent::new()
            .child(
                Button::new("passkey", "Continue with a passkey")
                    .icon(IconName::FingerprintPattern)
                    .variant(ButtonVariant::Outline)
                    .w_full()
                    .on_click(|_, window, cx| not_here(window, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .text_color(cx.theme().colors.muted_foreground)
                    .child(line())
                    .child("or")
                    .child(line()),
            )
            .child(
                Field::new("email", "Email")
                    .target(self.email.focus_handle(cx))
                    .error(self.error)
                    .child(self.email.clone()),
            )
            .child(
                Checkbox::new("remember", "Keep me signed in")
                    .checked(self.remember)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.remember = *on;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("send", "Send me a code")
                    .trailing_icon(IconName::ArrowRight)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
            )
    }

    fn code_step(&self, cx: &mut Context<Self>) -> CardContent {
        let help = if self.done {
            "You are in."
        } else {
            "It has 6 digits and works for 10 minutes."
        };
        CardContent::new()
            .child(
                Field::new("code", "Code")
                    .target(self.code.focus_handle(cx))
                    .description(help)
                    .error(self.error)
                    .child(self.code.clone()),
            )
            .child(
                Button::new("back", "Use another email")
                    .variant(ButtonVariant::Ghost)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sent = false;
                        this.done = false;
                        this.error = None;
                        cx.notify();
                    })),
            )
    }
}

fn not_here(window: &mut Window, cx: &mut App) {
    Toast::new("This example only signs in with an email").show(window, cx);
}

impl Render for SignIn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let (accent, muted) = (colors.charts[1], colors.muted_foreground);
        let rings = (0..9u8).map(|index| {
            let step = f32::from(index);
            let size = 180. + step * 74. + step * step * 6.;
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex_none()
                        .size(px(size))
                        .rounded_full()
                        .border_1()
                        .border_color(accent.opacity(0.6 - step * 0.06)),
                )
        });
        let (title, text) = if self.sent {
            let email = self.email.read(cx).value();
            ("Check your inbox", format!("We sent a code to {email}."))
        } else {
            ("Welcome back", "Sign in to open your projects.".to_string())
        };
        let step = if self.sent {
            self.code_step(cx)
        } else {
            self.email_step(cx)
        };

        div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size_full()
            .overflow_hidden()
            .children(rings)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::LG)
                    .w(px(360.))
                    .child(
                        Card::new()
                            .w_full()
                            .shadow_lg()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(space::XS)
                                    .px(space::LG)
                                    .pt(space::SM)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(44.))
                                            .mb(space::SM)
                                            .rounded(px(12.))
                                            .bg(accent)
                                            .text_color(gpui::black())
                                            .child(Icon::new(IconName::Box).size(gpui::rems(1.4))),
                                    )
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(div().text_color(muted).child(text)),
                            )
                            .child(step),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(space::XS)
                            .text_color(muted)
                            .child("New here?")
                            .child(Link::new("create", "Create an account").on_click(not_here)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn asks_for_an_email_and_then_for_the_code(cx: &mut TestAppContext) {
        let (form, cx) = open(cx, SignIn::new);
        form.update(cx, |form, cx| {
            form.submit(cx);
            assert!(form.error.is_some() && !form.sent);
            form.email
                .update(cx, |email, cx| email.set_value("ana@example.com", cx));
            form.submit(cx);
            assert!(form.error.is_none() && form.sent);
        });
        cx.run_until_parked();
        let code = form.read_with(cx, |form, _| form.code.clone());
        cx.update(|window, cx| window.focus(&code.focus_handle(cx), cx));
        cx.simulate_input("111111");
        assert!(form.read_with(cx, |form, _| form.error.is_some() && !form.done));
        cx.simulate_keystrokes("backspace backspace backspace backspace backspace backspace");
        cx.simulate_input(RIGHT_CODE);
        assert!(form.read_with(cx, |form, _| form.error.is_none() && form.done));
    }
}
