use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    Button, ButtonVariant, IconName, NotificationCenter, NotificationItem, Popover, ToastVariant,
};

pub struct Example {
    open: bool,
    unread: bool,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            open: false,
            unread: true,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = if self.unread {
            Button::new("open", "1 new").icon(IconName::Bell)
        } else {
            Button::icon_only("open", "Notifications", IconName::Bell)
        };
        let center = NotificationCenter::new("notifications", "Notifications")
            .items([
                NotificationItem::new("update", "Version 1.4 is ready", "Now")
                    .description("It installs when you close the application.")
                    .variant(ToastVariant::Info)
                    .unread(self.unread),
                NotificationItem::new("invite", "Ana joined the project", "Monday")
                    .icon(IconName::UserPlus),
            ])
            .on_open(cx.listener(|this, _: &usize, _, cx| {
                this.unread = false;
                cx.notify();
            }));
        div().child(
            Popover::new("popover", trigger.variant(ButtonVariant::Outline))
                .open(self.open)
                .w(px(360.))
                .p_0()
                .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                    this.open = *open;
                    cx.notify();
                }))
                .child(div().h(px(260.)).child(center)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_from_the_bell(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.open));
    }
}
