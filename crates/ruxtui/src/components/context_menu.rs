use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, IntoElement, KeyDownEvent, Keystroke, MouseButton,
    ParentElement, Pixels, Point, RenderOnce, SharedString, StyleRefinement, Styled, Window,
    canvas, div, prelude::*, px,
};

use super::{
    MenuList, focus,
    menu::{Menu, Start},
    overlay::{Align, Placement, Side},
};

/// Distance from the pointer to the menu, so that it is not over the first item.
const POINTER_GAP: f32 = 2.;

/// Menu of actions that opens with a right click on its content.
///
/// The content can be anything, and the area takes styles like any element. The menu opens
/// at the pointer and keeps by itself whether it is open. Screen readers announce `label`
/// as its name.
///
/// Shift+F10 and the Menu key open it next to the focused control inside the area. An area
/// without controls has no keyboard focus, so offer its actions somewhere else too. In the
/// menu, the keys are those of [`DropdownMenu`](super::DropdownMenu). Focus goes back to
/// where it was when the menu closes.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{ContextMenu, Item, MenuEntry, MenuList};
/// ContextMenu::new("file-menu", "File actions")
///     .menu(
///         MenuList::new()
///             .item(MenuEntry::new("Rename").on_click(|_, _window, _cx| println!("renamed")))
///             .separator()
///             .item(MenuEntry::new("Delete").destructive(true)),
///     )
///     .child(Item::new("file", "report.pdf").on_click(|_, _window, _cx| println!("opened")));
/// ```
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    label: SharedString,
    menu: MenuList,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ContextMenu {
    /// Creates an area with an empty menu, which does not open. Screen readers announce
    /// `label` when the menu opens. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            menu: MenuList::new(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the items.
    pub fn menu(mut self, menu: MenuList) -> Self {
        self.menu = menu;
        self
    }
}

impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct Area {
    bounds: Bounds<Pixels>,
    /// Where the menu opens, from the corner of the area, so that it follows a scroll.
    target: Point<Pixels>,
    /// Whether the keyboard asked for the menu and the next frame has to find its place.
    asked: bool,
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    area: Entity<Area>,
    menu: Menu,
}

impl Behavior {
    fn open_at(&self, position: Point<Pixels>, start: Start, window: &mut Window, cx: &mut App) {
        self.area
            .update(cx, |area, _| area.target = position - area.bounds.origin);
        self.menu.open(start, window, cx);
    }

    fn open_at_focus(&self, window: &mut Window, cx: &mut App) {
        self.area.update(cx, |area, cx| {
            area.asked = true;
            cx.notify();
        });
        focus::reveal(window, cx);
    }

    /// Measures the area, and finds the focused control in it if the keyboard asked for the
    /// menu. It has to come after the content: a control asks to be shown while GPUI places
    /// it, and that request is the only way to know where it is.
    fn measure(self) -> impl IntoElement {
        canvas(
            move |bounds, window, cx| {
                let asked = self.area.update(cx, |area, _| {
                    area.bounds = bounds;
                    std::mem::take(&mut area.asked)
                });
                if !asked {
                    return;
                }
                let control = window.take_autoscroll();
                if let Some(control) = control {
                    // The areas around this one still have to show the control.
                    window.request_autoscroll(control);
                }
                let position = control.map_or(bounds.origin, |control| control.bottom_left());
                window.defer(cx, move |window, cx| {
                    self.open_at(position, Start::First, window, cx);
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

/// The key of the menu is `contextmenu` on the web and `menu` elsewhere.
fn asks_for_menu(keystroke: &Keystroke) -> bool {
    let modifiers = keystroke.modifiers;
    match keystroke.key.as_str() {
        "menu" | "contextmenu" => !modifiers.modified(),
        "f10" => modifiers.shift && modifiers.number_of_modifiers() == 1,
        _ => false,
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let menu = Menu::new(&self.id, self.menu, window, cx);
        let area = window.use_keyed_state((self.id.clone(), "area"), cx, |_, _| Area::default());
        let target = area.read(cx).target;
        // To the side: near an edge of the window it then never covers the pointer.
        let placement = Placement {
            gap: px(POINTER_GAP),
            ..Placement::new(Side::Right, Align::Start)
        };
        let layer = menu.layer(Bounds::default(), placement, self.label, window, cx);
        let behavior = Behavior { area, menu };
        let (mouse, keys) = (behavior.clone(), behavior.clone());

        let mut content = div().relative();
        content.style().refine(&self.style);
        content
            .id(self.id)
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                mouse.open_at(event.position, Start::Nothing, window, cx);
                cx.stop_propagation();
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if asks_for_menu(&event.keystroke) {
                    keys.open_at_focus(window, cx);
                    cx.stop_propagation();
                }
            })
            .children(self.children)
            .child(behavior.measure())
            .children(layer.map(|layer| div().absolute().left(target.x).top(target.y).child(layer)))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::{
        Button, IconName, MenuEntry, ScrollArea,
        components::testing::{click, draw, press, wait},
    };

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn action(name: &'static str, log: &Log) -> MenuEntry {
        let log = log.clone();
        MenuEntry::new(name).on_click(move |_, _, _| log.borrow_mut().push(name))
    }

    fn button(name: &'static str, log: &Log) -> impl IntoElement + use<> {
        let log = log.clone();
        div()
            .debug_selector(move || name.into())
            .child(Button::new(name, name).on_click(move |_, _, _| log.borrow_mut().push(name)))
    }

    /// An area of 400px by 300px with two buttons, and a third button under it.
    fn show(cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
        let log = Log::default();
        let shared = log.clone();
        let cx = draw(cx, move || {
            let more = MenuList::new().item(action("Email", &shared));
            let menu = MenuList::new()
                .item(action("Rename", &shared).icon(IconName::Pencil))
                .item(MenuEntry::submenu("Share", more))
                .item(action("Delete", &shared).destructive(true));
            div()
                .child(
                    ContextMenu::new("area", "File actions")
                        .menu(menu)
                        .w(px(400.))
                        .h(px(300.))
                        .p(px(20.))
                        .child(button("first", &shared))
                        .child(button("second", &shared)),
                )
                .child(button("outside", &shared))
        });
        (log, cx)
    }

    fn right_click(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn menu(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.run_until_parked();
        cx.debug_bounds("ruxtui-menu-0")
    }

    fn origin(cx: &mut VisualTestContext) -> Point<Pixels> {
        menu(cx).expect("the menu is open").origin
    }

    #[gpui::test]
    fn a_right_click_opens_it_at_the_pointer(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        cx.simulate_click(at(200., 200.), Modifiers::default());
        assert!(menu(cx).is_none(), "a left click is for the content");
        right_click(cx, at(200., 200.));
        assert_eq!(origin(cx), at(202., 200.));
        assert_eq!(menu(cx).unwrap().size.width, px(144.));
        press(cx, "enter");
        assert!(menu(cx).is_some(), "no item is active yet");
        click(cx, "ruxtui-menu-0-0");
        assert!(menu(cx).is_none());
        assert_eq!(*log.borrow(), ["Rename"]);
    }

    #[gpui::test]
    fn another_right_click_moves_it(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        press(cx, "tab");
        right_click(cx, at(200., 200.));
        press(cx, "down down right");
        assert!(cx.debug_bounds("ruxtui-menu-1").is_some());
        right_click(cx, at(100., 150.));
        assert_eq!(origin(cx), at(102., 150.));
        assert!(cx.debug_bounds("ruxtui-menu-1").is_none(), "it starts over");

        let inside = menu(cx).unwrap().center();
        right_click(cx, inside);
        assert_eq!(
            origin(cx),
            at(102., 150.),
            "the menu is not part of the area"
        );

        right_click(cx, at(200., 500.));
        assert!(menu(cx).is_none(), "outside the area it only closes");
    }

    #[gpui::test]
    fn focus_goes_back_after_it_moves(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab");
        right_click(cx, at(200., 200.));
        right_click(cx, at(100., 150.));
        press(cx, "escape");
        assert!(menu(cx).is_none());
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["first"]);

        right_click(cx, at(200., 200.));
        cx.simulate_click(at(50., 250.), Modifiers::default());
        assert!(menu(cx).is_none());
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["first", "first"], "after a click outside");
    }

    #[gpui::test]
    fn a_right_click_on_a_control_gives_it_the_focus(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        let second = cx.debug_bounds("second").unwrap();
        right_click(cx, second.origin + at(10., 10.));
        press(cx, "down enter enter");
        assert_eq!(*log.borrow(), ["Rename", "second"]);
    }

    #[gpui::test]
    fn tab_works_after_it_closes_with_nothing_to_go_back_to(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        right_click(cx, at(200., 200.));
        right_click(cx, at(210., 200.));
        press(cx, "escape tab enter");
        assert!(menu(cx).is_none());
        assert_eq!(*log.borrow(), ["first"]);
    }

    #[gpui::test]
    fn the_keyboard_opens_it_under_the_focused_control(cx: &mut TestAppContext) {
        for key in ["shift-f10", "menu", "contextmenu"] {
            let (log, cx) = show(cx);
            press(cx, "tab tab");
            press(cx, key);
            let control = cx.debug_bounds("second").unwrap();
            let opened = origin(cx);
            assert!(opened.y >= control.bottom(), "{key}");
            assert!(opened.y <= control.bottom() + px(4.), "{key}");
            assert!((opened.x - control.left()).abs() <= px(4.), "{key}");

            press(cx, key);
            assert_eq!(origin(cx), opened, "nothing changes in the menu");
            press(cx, "enter");
            assert!(menu(cx).is_none());
            press(cx, "enter");
            assert_eq!(*log.borrow(), ["Rename", "second"], "{key}");
        }
    }

    #[gpui::test]
    fn other_keys_and_other_places_do_not_open_it(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        press(cx, "shift-f10 menu");
        assert!(menu(cx).is_none(), "nothing has the focus");
        press(cx, "tab f10 ctrl-shift-f10 ctrl-menu down");
        assert!(menu(cx).is_none());
        press(cx, "tab tab shift-f10 menu");
        assert!(menu(cx).is_none(), "the focus is outside");
    }

    #[gpui::test]
    fn stays_in_the_window_and_off_the_pointer(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ContextMenu::new("area", "Actions")
                .menu(MenuList::new().items((0..6).map(|n| MenuEntry::new(format!("Item {n}")))))
                .w(px(500.))
                .h(px(400.))
        });
        cx.simulate_resize(size(px(500.), px(400.)));
        for (x, y) in [(498., 398.), (498., 2.), (2., 398.), (250., 398.)] {
            right_click(cx, at(x, y));
            let menu = menu(cx).unwrap();
            assert!(menu.top() >= px(0.) && menu.bottom() <= px(392.), "{x} {y}");
            assert!(menu.left() >= px(0.) && menu.right() <= px(500.), "{x} {y}");
            assert!(!menu.contains(&at(x, y)), "{x} {y}");
        }
    }

    #[gpui::test]
    fn a_long_menu_fits_in_the_window(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ContextMenu::new("area", "Actions")
                .menu(MenuList::new().items((0..60).map(|n| MenuEntry::new(format!("Item {n}")))))
                .w(px(500.))
                .h(px(400.))
        });
        cx.simulate_resize(size(px(500.), px(400.)));
        right_click(cx, at(100., 200.));
        let menu = menu(cx).unwrap();
        assert_eq!((menu.top(), menu.bottom()), (px(8.), px(392.)));
    }

    #[gpui::test]
    fn the_inner_area_wins(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            let inner = ContextMenu::new("inner", "Inner")
                .menu(MenuList::new().items(["One", "Two"].map(MenuEntry::new)))
                .size(px(100.))
                .child(Button::new("button", "Button"));
            ContextMenu::new("outer", "Outer")
                .menu(MenuList::new().item(MenuEntry::new("Only")))
                .size(px(300.))
                .child(inner)
        });
        right_click(cx, at(50., 80.));
        assert!(cx.debug_bounds("ruxtui-menu-0-1").is_some());
        right_click(cx, at(200., 200.));
        assert!(menu(cx).is_some());
        assert!(cx.debug_bounds("ruxtui-menu-0-1").is_none());
        press(cx, "escape tab shift-f10");
        assert!(menu(cx).is_some());
        assert!(cx.debug_bounds("ruxtui-menu-0-1").is_some());
    }

    #[gpui::test]
    fn stays_closed_without_items(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ContextMenu::new("area", "Actions")
                .size(px(200.))
                .child(Button::new("button", "Button"))
        });
        right_click(cx, at(100., 100.));
        press(cx, "tab shift-f10");
        assert!(menu(cx).is_none());
    }

    #[gpui::test]
    fn finds_a_control_that_was_scrolled(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            let rows = ["row-0", "row-1", "row-2", "row-3", "row-4", "row-5"];
            let rows = rows.map(|name| button(name, &Log::default()));
            ContextMenu::new("area", "Actions")
                .menu(MenuList::new().item(MenuEntry::new("Open")))
                .child(
                    ScrollArea::new("rows", "Rows")
                        .w(px(200.))
                        .h(px(80.))
                        .children(rows),
                )
        });
        press(cx, "shift-tab shift-f10");
        wait(cx, 16);
        let row = cx.debug_bounds("row-5").unwrap();
        assert!(row.bottom() <= px(80.));
        let opened = origin(cx);
        assert!(
            (opened.y - row.bottom()).abs() <= px(4.),
            "{opened:?} {row:?}"
        );
    }

    /// A control that is not from the library, and so cannot be found.
    #[derive(IntoElement)]
    struct Foreign;

    impl RenderOnce for Foreign {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let focus = focus::handle(&"foreign".into(), window, cx);
            div().id("foreign").track_focus(&focus).size(px(50.))
        }
    }

    #[gpui::test]
    fn opens_at_the_corner_for_a_control_it_cannot_find(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().pt(px(30.)).child(
                ContextMenu::new("area", "Actions")
                    .menu(MenuList::new().item(MenuEntry::new("Open")))
                    .child(Foreign),
            )
        });
        press(cx, "tab shift-f10");
        assert_eq!(origin(cx), at(2., 30.));
    }

    #[gpui::test]
    fn screen_readers_get_its_name(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        right_click(cx, at(200., 200.));
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        assert!(tree.contains("\"File actions\""), "{tree}");
    }
}
