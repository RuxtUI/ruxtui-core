use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, Button, ButtonVariant, DropdownMenu, Icon, IconName, Input, MenuEntry, MenuList,
    TitleBar, tokens::ControlSize,
};

pub struct Example {
    search: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            search: cx.new(|cx| {
                Input::new("Search", cx)
                    .placeholder("Search")
                    .size(ControlSize::Sm)
            }),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let file = Button::new("file", "File")
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm);
        div()
            .w_full()
            .border_1()
            .border_color(cx.theme().colors.border)
            .child(
                TitleBar::new("title-bar")
                    .icon(Icon::new(IconName::Command))
                    .title("Acme")
                    .child(
                        DropdownMenu::new("file-menu", file).menu(
                            MenuList::new()
                                .item(MenuEntry::new("New window"))
                                .item(MenuEntry::new("Open")),
                        ),
                    )
                    .center(div().w(px(200.)).child(self.search.clone()))
                    .trailing(
                        Button::icon_only("settings", "Settings", IconName::Settings)
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Sm),
                    ),
            )
            .child(div().h(px(120.)))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_search_takes_text(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab tab");
        cx.simulate_input("invoice");
        let value = example.read_with(cx, |example, cx| example.search.read(cx).value().clone());
        assert_eq!(value, "invoice");
    }
}
