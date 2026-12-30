use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ContextMenu, IconName, Item, MenuEntry, MenuList, tokens::space};

const FILES: [&str; 3] = ["Budget.xlsx", "Contract.pdf", "Notes.md"];

#[derive(Default)]
pub struct Example {
    last: Option<String>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = FILES.map(|file| {
            let action = |name: &'static str| {
                MenuEntry::new(name).on_click(cx.listener(move |this, _, _, cx| {
                    this.last = Some(format!("{name} {file}"));
                    cx.notify();
                }))
            };
            let share = MenuList::new().items(["Email", "Copy link"].map(action));
            let menu = MenuList::new()
                .item(action("Rename").icon(IconName::Pencil))
                .item(MenuEntry::submenu("Share", share).icon(IconName::Share2))
                .separator()
                .item(action("Delete").icon(IconName::Trash).destructive(true));
            let open = cx.listener(move |this, _, _, cx| {
                this.last = Some(format!("Open {file}"));
                cx.notify();
            });
            ContextMenu::new(format!("{file} menu"), format!("Actions for {file}"))
                .menu(menu)
                .child(Item::new(file, file).icon(IconName::File).on_click(open))
        });
        let last = self.last.as_deref().unwrap_or("None yet");

        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .w(px(320.))
            .children(files)
            .child(format!("Last action: {last}"))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn acts_on_the_focused_file(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab tab shift-f10");
        cx.simulate_keystrokes("s right enter");
        let last = example.read_with(cx, |example, _| example.last.clone());
        assert_eq!(last.as_deref(), Some("Email Contract.pdf"));
    }
}
