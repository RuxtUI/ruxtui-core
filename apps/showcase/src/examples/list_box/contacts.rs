use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Avatar, ListBox, ListBoxItem};

const CONTACTS: [(&str, &str); 6] = [
    ("Ada Lovelace", "ada@example.com"),
    ("Alan Turing", "alan@example.com"),
    ("Grace Hopper", "grace@example.com"),
    ("Joan Clarke", "joan@example.com"),
    ("João Silva", "joao@example.com"),
    ("Katherine Johnson", "katherine@example.com"),
];

#[derive(Default)]
pub struct Example {
    selected: Vec<SharedString>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        let count = format!("{} selected", self.selected.len());
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ListBox::new("contacts", "Contacts")
                    .searchable("Search contacts...")
                    .empty("No contacts found.")
                    .items(CONTACTS.map(|(name, email)| {
                        ListBoxItem::new(email, name)
                            .description(email)
                            .media(Avatar::new(email, name))
                    }))
                    .selected_many(self.selected.clone())
                    .on_change_many(cx.listener(|this, selected: &[SharedString], _, cx| {
                        this.selected = selected.to_vec();
                        cx.notify();
                    }))
                    .h(px(280.))
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
            .child(count)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn search_and_pick(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab");
        cx.simulate_input("joao");
        cx.simulate_keystrokes("enter");
        assert_eq!(
            example.read_with(cx, |example, _| example.selected.clone()),
            ["joao@example.com"]
        );
    }
}
