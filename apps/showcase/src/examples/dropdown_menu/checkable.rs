use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, DropdownMenu, MenuEntry, MenuList};

const ORDERS: [&str; 3] = ["Name", "Date", "Size"];

#[derive(Default)]
pub struct Example {
    hidden_files: bool,
    order: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hidden_files = MenuEntry::checkbox("Hidden files", self.hidden_files).on_click(
            cx.listener(|this, _, _, cx| {
                this.hidden_files = !this.hidden_files;
                cx.notify();
            }),
        );
        let orders = ORDERS.iter().enumerate().map(|(index, name)| {
            MenuEntry::radio(*name, self.order == index).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.order = index;
                    cx.notify();
                },
            ))
        });
        let menu = MenuList::new()
            .group("Show")
            .item(hidden_files)
            .separator()
            .group("Sort by")
            .items(orders);

        div().child(
            DropdownMenu::new(
                "view",
                Button::new("open", "View").variant(ButtonVariant::Outline),
            )
            .menu(menu),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn space_changes_several_values_in_one_go(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        cx.simulate_keystrokes("space end space");
        example.read_with(cx, |example, _| {
            assert!(example.hidden_files);
            assert_eq!(ORDERS[example.order], "Size");
        });
    }
}
