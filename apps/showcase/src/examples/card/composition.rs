use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    Badge, BadgeVariant, Button, ButtonVariant, Card, CardContent, CardDescription, CardFooter,
    CardHeader, CardTitle, Checkbox, IconName, Input, Label,
};

pub struct Example {
    name: Entity<Input>,
    private: bool,
    created: bool,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            name: cx.new(|cx| Input::new("Name", cx).placeholder("my-app")),
            private: true,
            created: false,
        }
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.set_value("", cx));
        self.private = true;
        self.created = false;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let created = Badge::new("Created")
            .icon(IconName::CircleCheck)
            .variant(BadgeVariant::Secondary);

        Card::new()
            .w_full()
            .max_w(px(384.))
            .child(
                CardHeader::new()
                    .child(CardTitle::new("New project"))
                    .child(CardDescription::new("Choose a name to get started"))
                    .when(self.created, |header| header.action(created)),
            )
            .child(
                CardContent::new()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(Label::new("Name").target(self.name.focus_handle(cx)))
                            .child(self.name.clone()),
                    )
                    .child(
                        Checkbox::new("private", "Private project")
                            .checked(self.private)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.private = *checked;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                CardFooter::new()
                    .child(Button::new("create", "Create").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.created = true;
                            cx.notify();
                        },
                    )))
                    .child(
                        Button::new("reset", "Reset")
                            .variant(ButtonVariant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| this.reset(cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn creates_and_resets_the_project(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("demo");
        activate(cx, 1);
        activate(cx, 1);
        example.read_with(cx, |example, cx| {
            assert_eq!(example.name.read(cx).value(), "demo");
            assert!(!example.private);
            assert!(example.created);
        });
        activate(cx, 1);
        example.read_with(cx, |example, cx| {
            assert_eq!(example.name.read(cx).value(), "");
            assert!(example.private);
            assert!(!example.created);
        });
    }
}
