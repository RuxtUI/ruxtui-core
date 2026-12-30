use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, ContextMenu, MenuEntry, MenuList};

#[derive(Default)]
pub struct Example {
    grid: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toggle_grid = cx.listener(|this, _, _, cx| {
            this.grid = !this.grid;
            cx.notify();
        });
        let menu =
            MenuList::new().item(MenuEntry::checkbox("Show grid", self.grid).on_click(toggle_grid));
        let theme = cx.theme();

        div().child(
            ContextMenu::new("canvas", "Canvas")
                .menu(menu)
                .flex()
                .items_center()
                .justify_center()
                .w(px(300.))
                .h(px(160.))
                .border_1()
                .border_dashed()
                .border_color(theme.colors.border)
                .rounded(theme.radius)
                .child(if self.grid {
                    "The grid is on"
                } else {
                    "Right-click here"
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, MouseButton, TestAppContext, point};

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn a_right_click_shows_the_choice(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        let center = point(px(150.), px(80.));
        cx.simulate_mouse_down(center, MouseButton::Right, Modifiers::default());
        cx.simulate_keystrokes("down enter");
        assert!(example.read_with(cx, |example, _| example.grid));
    }
}
