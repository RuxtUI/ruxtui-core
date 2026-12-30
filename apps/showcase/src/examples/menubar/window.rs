use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{MenuEntry, MenuList, Menubar};

#[derive(Default)]
pub struct Example {
    last: Option<&'static str>,
    hidden_sidebar: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let action = |name: &'static str| {
            MenuEntry::new(name).on_click(cx.listener(move |this, _, _, cx| {
                this.last = Some(name);
                cx.notify();
            }))
        };
        let sidebar = MenuEntry::checkbox("Sidebar", !self.hidden_sidebar).on_click(cx.listener(
            |this, _, _, cx| {
                this.hidden_sidebar = !this.hidden_sidebar;
                cx.notify();
            },
        ));
        let recent = MenuList::new().items(["notes.md", "budget.csv"].map(action));
        let file = MenuList::new()
            .item(action("New file").shortcut("secondary-n"))
            .item(action("Open").shortcut("secondary-o"))
            .item(MenuEntry::submenu("Open recent", recent))
            .separator()
            .item(action("Save").shortcut("secondary-s"));
        let edit = MenuList::new()
            .item(action("Undo").shortcut("secondary-z"))
            .item(action("Redo").shortcut("secondary-shift-z").disabled(true))
            .separator()
            .item(action("Find").shortcut("secondary-f"));
        let view = MenuList::new()
            .item(sidebar)
            .separator()
            .item(action("Zoom in"))
            .item(action("Zoom out"));

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                Menubar::new("menus", "Application")
                    .menu("File", file)
                    .menu("Edit", edit)
                    .menu("View", view),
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
    fn goes_from_one_menu_to_the_next(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        cx.simulate_keystrokes("right down enter");
        let last = example.read_with(cx, |example, _| example.last);
        assert_eq!(last, Some("Find"));

        activate(cx, 0);
        cx.simulate_keystrokes("right space");
        assert!(example.read_with(cx, |example, _| example.hidden_sidebar));
    }
}
