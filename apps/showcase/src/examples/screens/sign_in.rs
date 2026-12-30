use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    Button, ButtonVariant, Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle,
    Checkbox, Field, IconName, Input,
};

/// One field, a clear error and a second step after the link is sent.
pub struct SignIn {
    email: Entity<Input>,
    remember: bool,
    error: Option<&'static str>,
    sent: bool,
}

impl SignIn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            email: cx.new(|cx| Input::new("Email", cx).placeholder("ana@example.com")),
            remember: true,
            error: None,
            sent: false,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let valid = self.email.read(cx).value().contains('@');
        self.error = (!valid).then_some("Enter an email with an @.");
        self.sent = valid;
        self.email
            .update(cx, |email, cx| email.set_invalid(!valid, cx));
        cx.notify();
    }

    fn form(&self, cx: &mut Context<Self>) -> Card {
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Sign in"))
                    .child(CardDescription::new(
                        "We send a link, so there is no password",
                    )),
            )
            .child(
                CardContent::new()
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
                    ),
            )
            .child(
                CardFooter::new().child(
                    Button::new("send", "Send link")
                        .icon(IconName::Mail)
                        .w_full()
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                ),
            )
    }

    fn sent(&self, cx: &mut Context<Self>) -> Card {
        let email = self.email.read(cx).value().clone();
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Check your inbox"))
                    .child(CardDescription::new(format!("The link went to {email}"))),
            )
            .child(
                CardFooter::new().child(
                    Button::new("back", "Use another email")
                        .variant(ButtonVariant::Outline)
                        .w_full()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sent = false;
                            cx.notify();
                        })),
                ),
            )
    }
}

impl Render for SignIn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = if self.sent {
            self.sent(cx)
        } else {
            self.form(cx)
        };
        div().w_full().max_w(px(384.)).child(card)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn asks_again_until_the_email_is_valid(cx: &mut TestAppContext) {
        let (sign_in, cx) = open(cx, SignIn::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("ana");
        activate(cx, 2);
        sign_in.read_with(cx, |sign_in, _| {
            assert!(sign_in.error.is_some() && !sign_in.sent)
        });

        cx.simulate_keystrokes("shift-tab shift-tab end");
        cx.simulate_input("@example.com");
        activate(cx, 2);
        sign_in.read_with(cx, |sign_in, _| {
            assert!(sign_in.error.is_none() && sign_in.sent)
        });
    }
}
