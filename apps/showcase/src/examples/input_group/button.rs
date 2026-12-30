use gpui::{
    ClipboardItem, Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px,
};
use ruxtui::{Button, ButtonVariant, IconName, Input, InputChange, InputGroup};

pub struct Example {
    link: Entity<Input>,
    copied: bool,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let link = cx.new(|cx| Input::new("Link", cx).default_value("https://example.com/invite"));
        let subscription = cx.subscribe(&link, |this, _, event, cx| {
            if let InputChange::Change(_) = event {
                this.copied = false;
                cx.notify();
            }
        });
        Self {
            link,
            copied: false,
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, icon) = if self.copied {
            ("Copied", IconName::Check)
        } else {
            ("Copy", IconName::Copy)
        };
        div().w_full().max_w(px(320.)).child(
            InputGroup::new(self.link.clone()).trailing(
                Button::icon_only("copy", label, icon)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let link = this.link.read(cx).value().to_string();
                        cx.write_to_clipboard(ClipboardItem::new_string(link));
                        this.copied = true;
                        cx.notify();
                    })),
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
    fn copies_the_link(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        activate(cx, 2);
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("https://example.com/invite"));
        assert!(example.read_with(cx, |example, _| example.copied));

        cx.simulate_keystrokes("shift-tab end");
        cx.simulate_input("s");
        assert!(!example.read_with(cx, |example, _| example.copied));
    }
}
