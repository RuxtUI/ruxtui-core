use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, DropdownMenu, IconName, MenuEntry, MenuList};

#[derive(Default)]
pub struct Example {
    last: Option<&'static str>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let action = |name: &'static str| {
            MenuEntry::new(name).on_click(cx.listener(move |this, _, _, cx| {
                this.last = Some(name);
                cx.notify();
            }))
        };
        let folders = MenuList::new()
            .items(["Drafts", "Reports"].map(action))
            .separator()
            .item(action("New folder"));
        let menu = MenuList::new()
            .item(action("Rename").icon(IconName::Pencil).shortcut("f2"))
            .item(
                action("Duplicate")
                    .icon(IconName::Copy)
                    .shortcut("secondary-d"),
            )
            .item(MenuEntry::submenu("Move to", folders).icon(IconName::Folder))
            .item(action("Download").icon(IconName::Download).disabled(true))
            .separator()
            .item(
                action("Delete")
                    .icon(IconName::Trash)
                    .shortcut("delete")
                    .destructive(true),
            );

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                DropdownMenu::new(
                    "file",
                    Button::new("open", "File")
                        .variant(ButtonVariant::Outline)
                        .trailing_icon(IconName::ChevronDown),
                )
                .menu(menu),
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
    fn runs_the_chosen_action(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        cx.simulate_keystrokes("m right down enter");
        let last = example.read_with(cx, |example, _| example.last);
        assert_eq!(last, Some("Reports"));
    }
}
