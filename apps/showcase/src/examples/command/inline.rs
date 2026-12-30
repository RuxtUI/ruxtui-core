use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{CommandItem, CommandPalette, IconName};

#[derive(Default)]
pub struct Example {
    last: Option<&'static str>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let action = |name: &'static str, icon| {
            CommandItem::new(name)
                .icon(icon)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.last = Some(name);
                    cx.notify();
                }))
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w_96()
            .child(
                CommandPalette::new("commands", "Commands")
                    .placeholder("Type a command or search...")
                    .group("Suggestions")
                    .item(action("Calendar", IconName::Calendar))
                    .item(action("Search mail", IconName::Mail))
                    .item(action("Calculator", IconName::Calculator).disabled(true))
                    .separator()
                    .group("Settings")
                    .item(action("Profile", IconName::User).shortcut("secondary-p"))
                    .item(
                        action("Billing", IconName::CreditCard)
                            .shortcut("secondary-b")
                            .keywords(["invoice", "payment"]),
                    )
                    .item(action("Settings", IconName::Settings).shortcut("secondary-s")),
            )
            .children(self.last.map(|name| format!("Last action: {name}")))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn finds_an_action_by_keyword(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab");
        cx.simulate_input("invoice");
        cx.simulate_keystrokes("enter");
        let last = example.read_with(cx, |example, _| example.last);
        assert_eq!(last, Some("Billing"));
    }
}
