use gpui::{App, ClickEvent, ElementId, IntoElement, RenderOnce, Window, prelude::*};

use super::{
    Button, MenuList,
    menu::{Menu, Start},
    overlay::{self, Align, Placement, Side},
};

/// Menu of actions that opens from a button.
///
/// Give it the button: DropdownMenu replaces its `on_click`, and screen readers use its
/// label as the name of the menu. It keeps by itself whether it is open.
///
/// Enter, Space, Down and Up open the menu from the button. In the menu, the arrows, Home,
/// End and the first letters of a name move, and Enter or Space choose. Space leaves the
/// menu open on a checkbox or a radio item. Right opens a submenu, Left and Escape go back
/// one menu, and Tab closes them all. Focus then goes back to the button.
///
/// ```
/// # use ruxtui::{Button, DropdownMenu, IconName, MenuEntry, MenuList};
/// DropdownMenu::new("file", Button::new("file-button", "File")).menu(
///     MenuList::new()
///         .item(
///             MenuEntry::new("Rename")
///                 .icon(IconName::Pencil)
///                 .on_click(|_, _window, _cx| println!("renamed")),
///         )
///         .separator()
///         .item(MenuEntry::new("Delete").destructive(true)),
/// );
/// ```
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    trigger: Button,
    menu: MenuList,
    side: Side,
    align: Align,
}

impl DropdownMenu {
    /// Creates an empty menu attached to `trigger`. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, trigger: Button) -> Self {
        Self {
            id: id.into(),
            trigger,
            menu: MenuList::new(),
            side: Side::default(),
            align: Align::Start,
        }
    }

    /// Sets the items.
    pub fn menu(mut self, menu: MenuList) -> Self {
        self.menu = menu;
        self
    }

    /// Side of the button where it opens. The default is below.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// How it lines up with the button. The default is the start.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let menu = Menu::new(&self.id, self.menu, window, cx);
        let is_open = menu.is_open(cx);
        let label = self.trigger.label.clone();
        let loading = self.trigger.loading;

        let toggle = menu.clone();
        let mut trigger = self.trigger.on_click(move |event, window, cx| {
            if toggle.is_open(cx) {
                return toggle.close(window, cx);
            }
            let start = match event {
                ClickEvent::Keyboard(_) => Start::First,
                _ => Start::Nothing,
            };
            toggle.open(start, window, cx);
        });
        trigger.expanded = Some(is_open);
        let (wrapper, bounds) =
            overlay::trigger(&self.id, [trigger.into_any_element()], window, cx);

        let placement = Placement::new(self.side, self.align);
        let layer = menu.layer(bounds, placement, label, window, cx);
        wrapper
            .id(self.id)
            // Its natural size, so that the layer lines up with the button.
            .flex()
            .flex_none()
            .when(!is_open && !loading, |this| {
                this.on_key_down(move |event, window, cx| {
                    let start = match event.keystroke.key.as_str() {
                        "down" => Start::First,
                        "up" => Start::Last,
                        _ => return,
                    };
                    if !event.keystroke.modifiers.modified() {
                        menu.open(start, window, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .children(layer)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext, point, px};

    use super::*;
    use crate::{
        AlertDialog, Dialog, MenuEntry, app_root,
        components::testing::{click, draw, press},
    };

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("ruxtui-menu-0").is_some()
    }

    fn one_item() -> MenuList {
        MenuList::new().item(MenuEntry::new("Rename"))
    }

    fn click_outside(cx: &mut VisualTestContext) {
        cx.simulate_click(point(px(700.), px(500.)), Modifiers::default());
    }

    #[gpui::test]
    fn the_button_opens_and_closes_it(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            DropdownMenu::new("menu", Button::new("open", "Open")).menu(one_item())
        });
        assert!(!is_open(cx));
        click(cx, "subject");
        assert!(is_open(cx));
        let button = cx.debug_bounds("subject").unwrap();
        let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
        assert_eq!(menu.origin, button.bottom_left() + point(px(0.), px(4.)));
        click(cx, "subject");
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(is_open(cx), "focus is on the button");
        click_outside(cx);
        assert!(!is_open(cx));
        press(cx, "space");
        assert!(is_open(cx), "and it goes back after a click outside");
    }

    #[gpui::test]
    fn down_and_up_open_it_at_each_end(cx: &mut TestAppContext) {
        for (keys, expected) in [
            ("tab down enter", Some(0)),
            ("tab up enter", Some(2)),
            ("tab ctrl-down", None),
            ("tab left", None),
        ] {
            let chosen = Rc::new(Cell::new(None));
            let result = chosen.clone();
            let cx = draw(cx, move || {
                let menu = MenuList::new().items((0..3).map(|index| {
                    let chosen = chosen.clone();
                    MenuEntry::new(format!("Item {index}"))
                        .on_click(move |_, _, _| chosen.set(Some(index)))
                }));
                DropdownMenu::new("menu", Button::new("open", "Open")).menu(menu)
            });
            press(cx, keys);
            assert!(!is_open(cx));
            assert_eq!(result.get(), expected, "{keys}");
        }
    }

    #[gpui::test]
    fn stays_closed_without_items_or_while_the_button_is_off(cx: &mut TestAppContext) {
        let button = || Button::new("open", "Open");
        let builds: [fn(Button) -> DropdownMenu; 3] = [
            |button| DropdownMenu::new("menu", button),
            |button| DropdownMenu::new("menu", button.disabled(true)).menu(one_item()),
            |button| DropdownMenu::new("menu", button.loading(true)).menu(one_item()),
        ];
        for build in builds {
            let cx = draw(cx, move || build(button()));
            click(cx, "subject");
            press(cx, "tab enter down");
            assert!(!is_open(cx));
        }
    }

    #[gpui::test]
    fn opens_on_the_side_it_is_given(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            DropdownMenu::new("menu", Button::new("open", "Open"))
                .side(Side::Right)
                .align(Align::Start)
                .menu(one_item())
        });
        click(cx, "subject");
        let button = cx.debug_bounds("subject").unwrap();
        let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
        assert_eq!(menu.origin, button.top_right() + point(px(4.), px(0.)));
    }

    #[derive(Default)]
    struct Page {
        in_dialog: bool,
        dialog_closed: bool,
        asking: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let ask = cx.listener(|page, _: &ClickEvent, _, cx| {
                page.asking = true;
                cx.notify();
            });
            let menu = DropdownMenu::new("menu", Button::new("open", "Open")).menu(
                MenuList::new().item(MenuEntry::new("Delete").destructive(true).on_click(ask)),
            );
            let page = cx.weak_entity();
            let set_asking = move |asking, cx: &mut App| {
                page.update(cx, |page, cx| {
                    page.asking = asking;
                    cx.notify();
                })
                .unwrap();
            };
            let question = AlertDialog::new("question", "Delete?")
                .open(self.asking)
                .on_cancel(move |_, cx| set_asking(false, cx));
            let root = app_root(cx);
            if !self.in_dialog {
                return root.child(menu).child(question);
            }
            let page = cx.weak_entity();
            root.child(
                Dialog::new("dialog", "Dialog")
                    .open(true)
                    .on_close(move |_, cx| {
                        page.update(cx, |page, _| page.dialog_closed = true)
                            .unwrap();
                    })
                    .child(menu),
            )
        }
    }

    fn show(cx: &mut TestAppContext, page: Page) -> (Entity<Page>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let (page, cx) = cx.add_window_view(|_, _| page);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (page, cx)
    }

    #[gpui::test]
    fn a_dialog_opened_by_an_item_gives_focus_back_to_the_button(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::default());
        press(cx, "tab enter enter");
        assert!(page.read_with(cx, |page, _| page.asking));
        assert!(!is_open(cx));
        press(cx, "escape");
        assert!(!page.read_with(cx, |page, _| page.asking));
        press(cx, "enter");
        assert!(is_open(cx));
    }

    #[gpui::test]
    fn works_inside_a_dialog(cx: &mut TestAppContext) {
        let page = Page {
            in_dialog: true,
            ..Page::default()
        };
        let (page, cx) = show(cx, page);
        press(cx, "enter");
        assert!(is_open(cx));
        press(cx, "escape");
        assert!(!is_open(cx));
        assert!(!page.read_with(cx, |page, _| page.dialog_closed));
        press(cx, "escape");
        assert!(page.read_with(cx, |page, _| page.dialog_closed));
    }
}
