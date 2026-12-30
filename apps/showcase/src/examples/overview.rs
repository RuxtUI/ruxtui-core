use gpui::{
    Context, Div, Entity, Focusable, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Badge, BadgeVariant, Button, ButtonVariant, Card, CardContent, CardDescription,
    CardFooter, CardHeader, CardTitle, Checkbox, Icon, IconName, Input, Label, Select, Separator,
    Switch, Tooltip,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

const NOTIFICATIONS: [&str; 3] = ["Failed deployments", "Security alerts", "Weekly summary"];
const ROLES: [&str; 3] = ["Viewer", "Editor", "Owner"];

const DEPLOYMENTS: [(&str, &str, &str, BadgeVariant); 3] = [
    ("main", "2 minutes ago", "Ready", BadgeVariant::Primary),
    (
        "feat/themes",
        "1 hour ago",
        "Building",
        BadgeVariant::Secondary,
    ),
    (
        "fix/focus",
        "3 hours ago",
        "Failed",
        BadgeVariant::Destructive,
    ),
];

/// The components together, as they would appear in an application.
pub struct Overview {
    email: Entity<Input>,
    name: Entity<Input>,
    invite: Entity<Input>,
    accepted: bool,
    role: usize,
    notifications: [bool; NOTIFICATIONS.len()],
}

impl Overview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            email: cx.new(|cx| Input::new("Email", cx).placeholder("m@example.com")),
            name: cx.new(|cx| Input::new("Full name", cx).placeholder("Ana Souza")),
            invite: cx.new(|cx| Input::new("Invite by email", cx).placeholder("Email address")),
            accepted: true,
            role: 1,
            notifications: [true, true, false],
        }
    }

    fn account(&self, cx: &mut Context<Self>) -> Card {
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Create an account"))
                    .child(CardDescription::new(
                        "Enter your details below to get started",
                    ))
                    .action(Button::new("login", "Log in").variant(ButtonVariant::Link)),
            )
            .child(
                CardContent::new()
                    .child(field("Email", &self.email, cx))
                    .child(field("Full name", &self.name, cx))
                    .child(
                        Checkbox::new("terms", "I accept the terms")
                            .checked(self.accepted)
                            .on_change(cx.listener(|this, accepted: &bool, _, cx| {
                                this.accepted = *accepted;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                CardFooter::new()
                    .flex_col()
                    .child(
                        Button::new("sign-up", "Sign up")
                            .disabled(!self.accepted)
                            .w_full(),
                    )
                    .child(
                        Button::new("sign-up-email", "Email me a link")
                            .icon(IconName::Mail)
                            .variant(ButtonVariant::Outline)
                            .w_full(),
                    ),
            )
    }

    fn notifications(&self, cx: &mut Context<Self>) -> Card {
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Notifications"))
                    .child(CardDescription::new("Choose what you hear about")),
            )
            .child(
                CardContent::new().children(NOTIFICATIONS.into_iter().enumerate().map(
                    |(index, label)| {
                        Switch::new(label, label)
                            .checked(self.notifications[index])
                            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                                this.notifications[index] = *checked;
                                cx.notify();
                            }))
                    },
                )),
            )
    }

    fn deployments(&self, cx: &Context<Self>) -> Card {
        let muted = cx.theme().colors.muted_foreground;
        let rows = DEPLOYMENTS.map(|(branch, time, status, variant)| {
            div()
                .flex()
                .items_center()
                .gap(space::MD)
                .child(Icon::new(IconName::GitBranch).color(muted))
                .child(
                    div()
                        .flex_1()
                        .child(div().font_weight(weight::MEDIUM).child(branch))
                        .child(div().text_token(text::XS).text_color(muted).child(time)),
                )
                .child(Badge::new(status).variant(variant))
        });
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Deployments"))
                    .child(CardDescription::new("Latest activity on your project"))
                    .action(
                        Tooltip::new("new-deployment-tip", "New deployment").child(
                            Button::icon_only("new-deployment", "New deployment", IconName::Plus)
                                .variant(ButtonVariant::Outline)
                                .size(ControlSize::Sm),
                        ),
                    ),
            )
            .child(CardContent::new().children(rows))
    }

    fn team(&self, cx: &mut Context<Self>) -> Card {
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Invite your team"))
                    .child(CardDescription::new("They get access right away")),
            )
            .child(
                CardContent::new()
                    .child(
                        div()
                            .flex()
                            .gap(space::SM)
                            .child(div().flex_1().min_w_0().child(self.invite.clone()))
                            .child(
                                Button::new("invite", "Invite").trailing_icon(IconName::ArrowRight),
                            ),
                    )
                    .child(Separator::horizontal())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(Label::new("Role"))
                            .child(
                                div().w(px(144.)).child(
                                    Select::new("role", "Role")
                                        .options(ROLES)
                                        .selected(Some(self.role))
                                        .on_change(cx.listener(|this, role: &usize, _, cx| {
                                            this.role = *role;
                                            cx.notify();
                                        })),
                                ),
                            ),
                    ),
            )
    }
}

fn field(label: &'static str, input: &Entity<Input>, cx: &Context<Overview>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::SM)
        .child(Label::new(label).target(input.focus_handle(cx)))
        .child(input.clone())
}

fn column() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(space::XL)
        .min_w(px(280.))
}

impl Render for Overview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(space::XL)
            .w_full()
            .max_w(px(860.))
            .mx_auto()
            .child(column().child(self.account(cx)).child(self.team(cx)))
            .child(
                column()
                    .child(self.deployments(cx))
                    .child(self.notifications(cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn updates_its_controls(cx: &mut TestAppContext) {
        let (overview, cx) = open(cx, Overview::new);
        let terms = 4;
        activate(cx, terms);
        assert!(!overview.read_with(cx, |overview, _| overview.accepted));
        // The sign up button is now disabled, so Tab skips it.
        cx.simulate_keystrokes("tab tab tab tab down down enter");
        assert_eq!(overview.read_with(cx, |overview, _| overview.role), 2);
        let first_notification = 2;
        activate(cx, first_notification);
        assert_eq!(
            overview.read_with(cx, |overview, _| overview.notifications),
            [false, true, false]
        );
    }
}
