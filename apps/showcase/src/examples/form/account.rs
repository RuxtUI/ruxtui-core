use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Form, FormEvent, FormField, FormValue, tokens::space};

const TEAMS: [&str; 3] = ["Design", "Platform", "Support"];

pub struct Example {
    form: Entity<Form>,
    status: String,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let form = cx.new(|cx| {
            Form::new(
                [
                    FormField::text("name", "Name").required(),
                    FormField::text("email", "Email")
                        .placeholder("m@example.com")
                        .description("We only use it to sign you in.")
                        .required()
                        .check(|value| match value {
                            FormValue::Text(email) if !email.contains('@') => {
                                Some("Add an @ to the address".into())
                            }
                            _ => None,
                        }),
                    FormField::choice("team", "Team", TEAMS)
                        .placeholder("Pick a team")
                        .required(),
                    FormField::number("seats", "Seats")
                        .range(1., 50., 1.)
                        .value(FormValue::Number(1.)),
                    FormField::checkbox("terms", "Accept the terms").required(),
                ],
                cx,
            )
        });
        let subscription = cx.subscribe(&form, |this, _, event, cx| {
            this.status = match event {
                FormEvent::Change(_) => String::new(),
                FormEvent::Submit(values) => {
                    let team = values.choice("team").map_or("", |team| TEAMS[team]);
                    format!("{} joined {team}", values.text("name"))
                }
            };
            cx.notify();
        });
        Self {
            form,
            status: String::new(),
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .w_full()
            .max_w(px(320.))
            .child(self.form.clone())
            .child(
                div()
                    .text_color(cx.theme().colors.muted_foreground)
                    .child(self.status.clone()),
            )
    }
}
