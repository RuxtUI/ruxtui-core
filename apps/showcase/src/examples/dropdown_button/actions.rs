use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, DropdownButton, IconName, MenuEntry, MenuList};

#[derive(Default)]
pub struct Example {
    last: Option<&'static str>,
}

impl Example {
    fn run(&mut self, action: &'static str, cx: &mut Context<Self>) {
        self.last = Some(action);
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let others = ["Squash and merge", "Rebase and merge"].map(|name| {
            MenuEntry::new(name).on_click(cx.listener(move |this, _, _, cx| this.run(name, cx)))
        });

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                DropdownButton::new(
                    "merge",
                    Button::new("merge-now", "Merge")
                        .icon(IconName::GitMerge)
                        .on_click(cx.listener(|this, _, _, cx| this.run("Merge", cx))),
                )
                .menu_label("More ways to merge")
                .menu(MenuList::new().items(others)),
            )
            .children(self.last.map(|name| format!("Last action: {name}")))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn runs_the_main_action_and_the_ones_in_the_menu(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert_eq!(
            example.read_with(cx, |example, _| example.last),
            Some("Merge")
        );
        activate(cx, 1);
        cx.simulate_keystrokes("down enter");
        let last = example.read_with(cx, |example, _| example.last);
        assert_eq!(last, Some("Rebase and merge"));
    }
}
