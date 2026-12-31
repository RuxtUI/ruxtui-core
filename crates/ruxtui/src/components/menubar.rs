use std::rc::Rc;

use gpui::{
    App, Bounds, ClickEvent, Context, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent,
    KeystrokeEvent, MouseDownEvent, MouseMoveEvent, OperatingSystem, PlatformTarget, RenderOnce,
    Role, SharedString, StyleRefinement, Styled, Subscription, Window, canvas, div, prelude::*, px,
};

use super::{
    MenuList, focus,
    menu::{Exit, Menu, Start},
    overlay::{self, Align, Placement, Side},
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, text, weight},
};

mod app;
pub use app::AppMenubar;

const PADDING: f32 = 3.;
const TITLE_GAP: f32 = 2.;
/// How far a menu starts to the left of its title, so that their texts almost line up. It
/// is also part of the distance under the title.
const MENU_OUTSET: f32 = 4.;

/// The menus of a desktop window: File, Edit, View.
///
/// It is as tall as a control and takes styles like any element, so it can go inside a
/// title bar. Use one per window. It keeps by itself which menu is open.
///
/// Tab stops once in the bar. Left, Right, Home and End move between the titles, and
/// Enter, Space, Down and Up open a menu. While a menu is open, Left and Right go to the
/// neighboring one, and so does moving the pointer to its title. In the menu, the other
/// keys are those of [`DropdownMenu`](super::DropdownMenu).
///
/// On Windows and Linux, Alt or F10 also moves the focus to the bar, unless the application
/// binds the key or a dialog has the focus. Escape, Alt or F10 on a title gives the focus
/// back. A chosen item does so too, before its `on_click`, so an action that it dispatches
/// reaches the control that the user was on.
///
/// For the menus of the whole application, which macOS shows at the top of the screen, use
/// [`AppMenubar`].
///
/// ```
/// # use ruxtui::{MenuEntry, MenuList, Menubar};
/// Menubar::new("menus", "Application")
///     .menu(
///         "File",
///         MenuList::new()
///             .item(MenuEntry::new("Open").on_click(|_, _window, _cx| println!("open"))),
///     )
///     .menu("Edit", MenuList::new().item(MenuEntry::new("Undo")));
/// ```
#[derive(IntoElement)]
pub struct Menubar {
    id: ElementId,
    label: SharedString,
    menus: Vec<(SharedString, MenuList)>,
    style: StyleRefinement,
}

impl Menubar {
    /// Creates an empty bar. Screen readers announce `label`. The `id` must be unique in
    /// the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            menus: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Adds a menu at the end. One without items does not open.
    pub fn menu(mut self, title: impl Into<SharedString>, menu: MenuList) -> Self {
        self.menus.push((title.into(), menu));
        self
    }
}

impl Styled for Menubar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct Title {
    focus: FocusHandle,
    menu: Menu,
}

/// What had the focus before the user came to the bar with the mouse, Alt or F10. It can be
/// nothing.
struct Origin(Option<FocusHandle>);

struct State {
    titles: Rc<[Title]>,
    origin: Option<Origin>,
    /// Whether the Alt that is down was for something else, such as Alt+Tab or Alt+click.
    /// GPUI reports its release as if it had been pressed alone.
    alt_used: bool,
    _subscriptions: [Subscription; 3],
}

#[derive(Clone)]
struct Bar(Entity<State>);

impl Bar {
    fn new(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        Self(
            window.use_keyed_state((id.clone(), "bar"), cx, |window, cx| {
                let (this, own_window) = (cx.weak_entity(), window.window_handle().window_id());
                // Observed and not bound, so that the application can bind these keys.
                let keys = App::observe_keystrokes(cx, move |event, window, cx| {
                    if window.window_handle().window_id() == own_window
                        && let Some(state) = this.upgrade()
                    {
                        Self(state).on_keystroke(event, window, cx);
                    }
                });
                let spend_alt = |state: &mut State, window: &mut Window, _: &mut Context<State>| {
                    state.alt_used |= window.modifiers().alt;
                };
                State {
                    titles: Rc::new([]),
                    origin: None,
                    alt_used: false,
                    _subscriptions: [
                        keys,
                        // Alt+Tab.
                        cx.observe_window_activation(window, spend_alt),
                        // On Linux, Alt and a drag move the window without telling it.
                        cx.observe_window_bounds(window, spend_alt),
                    ],
                }
            }),
        )
    }

    fn titles(&self, cx: &App) -> Rc<[Title]> {
        self.0.read(cx).titles.clone()
    }

    fn focused(&self, window: &Window, cx: &App) -> Option<usize> {
        self.titles(cx)
            .iter()
            .position(|title| title.focus.is_focused(window))
    }

    fn opened(&self, cx: &App) -> Option<usize> {
        self.titles(cx)
            .iter()
            .position(|title| title.menu.is_open(cx))
    }

    fn is_active(&self, window: &Window, cx: &App) -> bool {
        self.opened(cx).is_some() || self.focused(window, cx).is_some()
    }

    /// Moves the focus to a title and closes the menu that is open.
    fn go_to(&self, index: usize, window: &mut Window, cx: &mut App) {
        if !self.is_active(window, cx) {
            let origin = Origin(window.focused(cx));
            self.0.update(cx, |state, _| state.origin = Some(origin));
        }
        let titles = self.titles(cx);
        if let Some(opened) = self.opened(cx) {
            titles[opened].menu.close(window, cx);
        }
        window.focus(&titles[index].focus, cx);
    }

    fn open(&self, index: usize, start: Start, window: &mut Window, cx: &mut App) {
        self.go_to(index, window, cx);
        self.titles(cx)[index].menu.open(start, window, cx);
    }

    /// Closes the menu that is open and gives the focus back, unless the user came with Tab.
    fn leave(&self, window: &mut Window, cx: &mut App) {
        if let Some(opened) = self.opened(cx) {
            self.titles(cx)[opened].menu.close(window, cx);
        }
        if self.focused(window, cx).is_none() {
            return;
        }
        match self.0.update(cx, |state, _| state.origin.take()) {
            Some(Origin(Some(control))) => window.focus(&control, cx),
            Some(Origin(None)) => window.blur(cx),
            None => {}
        }
    }

    fn on_exit(&self, index: usize, exit: Exit, window: &mut Window, cx: &mut App) {
        let count = self.titles(cx).len();
        let neighbor = match exit {
            Exit::Previous => (index + count - 1) % count,
            Exit::Next => (index + 1) % count,
            Exit::Done => return self.leave(window, cx),
        };
        self.open(neighbor, Start::First, window, cx);
    }

    fn on_click(&self, index: usize, event: &ClickEvent, window: &mut Window, cx: &mut App) {
        if self.opened(cx) == Some(index) {
            return self.leave(window, cx);
        }
        let start = match event {
            ClickEvent::Keyboard(_) => Start::First,
            _ => Start::Nothing,
        };
        self.open(index, start, window, cx);
    }

    fn on_pointer(&self, index: usize, window: &mut Window, cx: &mut App) {
        if self.opened(cx).is_some_and(|opened| opened != index) {
            self.open(index, Start::Nothing, window, cx);
        }
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let Some(focused) = self.focused(window, cx) else {
            return;
        };
        if event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => self.open(focused, Start::First, window, cx),
            "up" => self.open(focused, Start::Last, window, cx),
            "escape" if self.0.read(cx).origin.is_some() => self.leave(window, cx),
            _ => {
                let titles = self.titles(cx);
                let handles: Vec<_> = titles.iter().map(|title| title.focus.clone()).collect();
                focus::rove(&handles, event, window, cx);
                return;
            }
        }
        cx.stop_propagation();
    }

    /// Alt and F10, wherever the focus is. GPUI sends an Alt pressed alone when it goes up.
    fn on_keystroke(&self, event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
        let alt_used = self
            .0
            .update(cx, |state, _| std::mem::take(&mut state.alt_used));
        let keystroke = &event.keystroke;
        let asks_for_bar = match keystroke.key.as_str() {
            // The last Alt of Alt+Tab comes before the window is active again.
            "alt" => !alt_used && window.is_window_active(),
            "f10" => !keystroke.modifiers.modified(),
            _ => false,
        };
        if !asks_for_bar || event.action.is_some() || !takes_keys(cx) {
            return;
        }
        if self.is_active(window, cx) {
            self.leave(window, cx);
        } else {
            let in_layer = event
                .context_stack
                .iter()
                .any(|context| context.contains(overlay::KEY_CONTEXT));
            if in_layer || self.titles(cx).is_empty() {
                return;
            }
            self.go_to(0, window, cx);
        }
        // Windows opens the menu of the window with an F10 that nothing takes.
        cx.stop_propagation();
    }

    /// Notices an Alt that is held for the mouse.
    fn watch_alt(self) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let presses = self.0.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, _, _, cx| {
                    presses.update(cx, |state, _| state.alt_used = event.modifiers.alt);
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                    self.0.update(cx, |state, _| {
                        let dragging = event.pressed_button.is_some();
                        state.alt_used = event.modifiers.alt && (state.alt_used || dragging);
                    });
                });
            },
        )
        .absolute()
        .size_0()
    }
}

/// On macOS these keys mean something else, and in a browser they belong to it.
fn takes_keys(cx: &App) -> bool {
    let platform = cx.platform_info();
    platform.target == PlatformTarget::Native
        && matches!(
            platform.os,
            OperatingSystem::Windows | OperatingSystem::Linux | OperatingSystem::FreeBsd
        )
}

impl RenderOnce for Menubar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bar = Bar::new(&self.id, window, cx);
        let (names, lists): (Vec<_>, Vec<_>) = self.menus.into_iter().unzip();
        let count = names.len();
        let ids: Vec<ElementId> = (0..count)
            .map(|index| (self.id.clone(), index.to_string()).into())
            .collect();
        let menus: Vec<_> = ids
            .iter()
            .zip(lists)
            .map(|(id, list)| Menu::new(id, list, window, cx))
            .collect();
        let opened = menus.iter().position(|menu| menu.is_open(cx));
        let handles = focus::roving(ids.iter().cloned(), opened.unwrap_or(0), window, cx);
        let titles: Rc<[Title]> = handles
            .into_iter()
            .zip(menus)
            .map(|(focus, menu)| Title { focus, menu })
            .collect();
        bar.0.update(cx, |state, _| state.titles = titles.clone());
        if !bar.is_active(window, cx) {
            // The user went somewhere else, so there is no way back.
            bar.0.update(cx, |state, _| state.origin = None);
        }

        let placement = Placement::new(Side::Bottom, Align::Start);
        let outset = |title: Bounds<_>| title.dilate(px(MENU_OUTSET));
        let mut children = Vec::new();
        for (index, (name, id)) in names.into_iter().zip(&ids).enumerate() {
            let Title { focus, menu } = &titles[index];
            let is_open = opened == Some(index);
            let is_focused = focus.is_focused(window);
            let theme = cx.theme();
            let (muted, ring) = (theme.colors.muted, theme.colors.ring);
            let radius = theme.radius_sm();
            let (click, pointer) = (bar.clone(), bar.clone());
            let title = focus::track(div().id(index), focus, cx)
                .role(Role::MenuItem)
                .aria_label(name.clone())
                .aria_expanded(is_open)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .debug_selector(move || format!("ruxtui-menubar-{index}"))
                .relative()
                .flex_none()
                .px(px(6.))
                .py(px(2.))
                .rounded(radius)
                .font_weight(weight::MEDIUM)
                .cursor_pointer()
                .hover(|style| style.bg(muted))
                .when(is_open || is_focused, |this| this.bg(muted))
                // Not only for the keyboard: Alt does not count as one for GPUI.
                .when(is_focused, |this| {
                    this.child(focus::inner_ring(ring).rounded(radius))
                })
                // The mouse leaves the focus where it is until a menu opens.
                .on_any_mouse_down(|_, window, _| window.prevent_default())
                .on_click(move |event, window, cx| click.on_click(index, event, window, cx))
                .on_mouse_move(move |_, window, cx| pointer.on_pointer(index, window, cx))
                .child(name.clone());
            let (wrapper, bounds) = overlay::trigger(id, [title.into_any_element()], window, cx);

            let exits = bar.clone();
            let layer = menu
                .clone()
                .in_bar(move |exit, window, cx| exits.on_exit(index, exit, window, cx))
                .layer(outset(bounds), placement, name, window, cx);
            children.push(wrapper.flex_none().children(layer.map(|layer| {
                div()
                    .absolute()
                    .top(px(-MENU_OUTSET))
                    .left(px(-MENU_OUTSET))
                    .child(layer)
            })));
        }

        let theme = cx.theme();
        let mut content = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(TITLE_GAP))
            .h(ControlSize::Md.height())
            .p(px(PADDING))
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.colors.border)
            .text_token(text::BASE);
        content.style().refine(&self.style);
        let keys = bar.clone();
        content
            .id(self.id)
            .role(Role::MenuBar)
            .aria_label(self.label)
            // A title bar behind it must not take its clicks to move the window.
            .block_mouse_except_scroll()
            .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
            .children(children)
            .child(bar.watch_alt())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        Modifiers, MouseButton, MouseUpEvent, PlatformInfo, TestAppContext, VisualTestContext,
        actions, point, size,
    };

    use super::*;
    use crate::{
        Button, Dialog, DropdownMenu, MenuEntry, Theme,
        components::testing::{click, draw, press, size_of},
    };

    actions!(menubar_tests, [Save]);

    type Log = Rc<RefCell<Vec<String>>>;
    type UseAlt<'a> = &'a dyn Fn(&mut VisualTestContext);

    fn action(name: &'static str, log: &Log) -> MenuEntry {
        let log = log.clone();
        MenuEntry::new(name).on_click(move |_, _, _| log.borrow_mut().push(name.into()))
    }

    /// Three menus with two items each. Edit has a submenu in its first one.
    fn menubar(log: &Log) -> Menubar {
        let find = MenuList::new()
            .item(action("Next", log))
            .item(action("Previous", log));
        Menubar::new("menus", "Application")
            .menu(
                "File",
                MenuList::new()
                    .item(action("Open", log))
                    .item(action("Close", log)),
            )
            .menu(
                "Edit",
                MenuList::new()
                    .item(MenuEntry::submenu("Find", find))
                    .item(action("Undo", log)),
            )
            .menu(
                "View",
                MenuList::new()
                    .item(MenuEntry::checkbox("Grid", false))
                    .item(
                        MenuEntry::new("Save")
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(Save), cx)),
                    ),
            )
    }

    /// The bar between two buttons. The buttons and what they save go to the log.
    fn show(cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
        let log = Log::default();
        let shared = log.clone();
        let cx = draw(cx, move || {
            let button = |name: &'static str| {
                let (clicks, saves) = (shared.clone(), shared.clone());
                div()
                    .debug_selector(move || name.into())
                    .on_action(move |_: &Save, _, _| {
                        saves.borrow_mut().push(format!("save {name}"));
                    })
                    .child(
                        Button::new(name, name)
                            .on_click(move |_, _, _| clicks.borrow_mut().push(name.into())),
                    )
            };
            div()
                .w(px(600.))
                .h(px(400.))
                .child(button("before"))
                .child(div().flex().child(menubar(&shared)))
                .child(div().pt(px(200.)).child(button("after")))
        });
        (log, cx)
    }

    /// Index of the open menu, found by where it is.
    fn opened(cx: &mut VisualTestContext) -> Option<usize> {
        cx.run_until_parked();
        let menu = cx.debug_bounds("ruxtui-menu-0")?;
        ["ruxtui-menubar-0", "ruxtui-menubar-1", "ruxtui-menubar-2"]
            .into_iter()
            .position(|title| {
                let title = cx.debug_bounds(title).unwrap();
                menu.origin == title.bottom_left() + point(px(-4.), px(8.))
            })
    }

    fn hover(cx: &mut VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).expect("painted").center();
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.run_until_parked();
    }

    fn tap_alt(cx: &mut VisualTestContext) {
        cx.simulate_modifiers_change(Modifiers::alt());
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
    }

    fn on(cx: &mut TestAppContext, os: OperatingSystem, target: PlatformTarget) {
        cx.set_platform_info(PlatformInfo { os, target });
    }

    fn on_windows(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Windows, PlatformTarget::Native);
    }

    #[gpui::test]
    fn tab_stops_once(cx: &mut TestAppContext) {
        for (keys, expected) in [
            ("tab tab tab enter", "after"),
            ("tab tab right right tab enter", "after"),
            ("tab tab right shift-tab enter", "before"),
        ] {
            let (log, cx) = show(cx);
            press(cx, keys);
            assert_eq!(*log.borrow(), [expected], "{keys}");
        }
    }

    #[gpui::test]
    fn arrows_move_between_the_titles(cx: &mut TestAppContext) {
        for (keys, expected) in [
            ("enter", Some(0)),
            ("space", Some(0)),
            ("right enter", Some(1)),
            ("left enter", Some(2)),
            ("right right right enter", Some(0)),
            ("end enter", Some(2)),
            ("end home enter", Some(0)),
            ("right down", Some(1)),
            ("up", Some(0)),
            ("ctrl-down", None),
            ("x", None),
        ] {
            let (_, cx) = show(cx);
            press(cx, "tab tab");
            press(cx, keys);
            assert_eq!(opened(cx), expected, "{keys}");
        }
    }

    #[gpui::test]
    fn down_and_up_open_a_menu_at_each_end(cx: &mut TestAppContext) {
        for (key, expected) in [("down", "Open"), ("enter", "Open"), ("up", "Close")] {
            let (log, cx) = show(cx);
            press(cx, "tab tab");
            press(cx, key);
            press(cx, "enter");
            assert_eq!(*log.borrow(), [expected], "{key}");
        }
    }

    #[gpui::test]
    fn left_and_right_go_to_the_neighboring_menu(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab tab enter left");
        assert_eq!(opened(cx), Some(2));
        press(cx, "right");
        assert_eq!(opened(cx), Some(0));
        press(cx, "right");
        assert_eq!(opened(cx), Some(1));

        press(cx, "right");
        assert_eq!(opened(cx), Some(1), "Right opens the submenu first");
        assert!(cx.debug_bounds("ruxtui-menu-1").is_some());
        press(cx, "left");
        assert_eq!(opened(cx), Some(1), "Left closes it first");
        assert!(cx.debug_bounds("ruxtui-menu-1").is_none());

        press(cx, "right right");
        assert_eq!(opened(cx), Some(2), "from inside the submenu");
        assert!(cx.debug_bounds("ruxtui-menu-1").is_none());
        press(cx, "left left down enter");
        assert_eq!(*log.borrow(), ["Close"], "on the first item of each menu");
    }

    #[gpui::test]
    fn escape_goes_back_to_the_title(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab tab right enter escape");
        assert_eq!(opened(cx), None);
        press(cx, "escape right enter");
        assert_eq!(opened(cx), Some(2), "Tab came here, so the focus stays");
        press(cx, "tab enter");
        assert_eq!(opened(cx), None);
        assert_eq!(*log.borrow(), ["after"], "Tab leaves from an open menu");
    }

    #[gpui::test]
    fn the_mouse_opens_and_closes(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        hover(cx, "ruxtui-menubar-1");
        assert_eq!(opened(cx), None, "the pointer alone does not open it");
        click(cx, "ruxtui-menubar-1");
        assert_eq!(opened(cx), Some(1));
        click(cx, "ruxtui-menubar-1");
        assert_eq!(opened(cx), None);

        click(cx, "ruxtui-menubar-0");
        hover(cx, "ruxtui-menubar-2");
        assert_eq!(opened(cx), Some(2));
        hover(cx, "ruxtui-menubar-0");
        assert_eq!(opened(cx), Some(0));
        press(cx, "right");
        assert_eq!(opened(cx), Some(1), "the keyboard goes on from there");
        press(cx, "left");
        click(cx, "ruxtui-menu-0-1");
        assert_eq!(opened(cx), None);
        assert_eq!(*log.borrow(), ["Close"]);
    }

    #[gpui::test]
    fn a_choice_and_a_press_outside_give_the_focus_back(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        click(cx, "ruxtui-menubar-0");
        cx.simulate_click(point(px(500.), px(300.)), Modifiers::default());
        assert_eq!(opened(cx), None);
        let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
        assert!(focused(cx).is_none(), "nothing had it");

        press(cx, "tab");
        for leave in ["outside", "title", "choice", "keys"] {
            click(cx, "ruxtui-menubar-2");
            hover(cx, "ruxtui-menubar-1");
            hover(cx, "ruxtui-menubar-2");
            match leave {
                "outside" => cx.simulate_click(point(px(500.), px(300.)), Modifiers::default()),
                "title" => click(cx, "ruxtui-menubar-2"),
                "choice" => click(cx, "ruxtui-menu-0-0"),
                _ => press(cx, "escape escape"),
            }
            assert_eq!(opened(cx), None, "{leave}");
            press(cx, "enter");
            assert_eq!(log.take(), ["before"], "{leave}");
        }

        click(cx, "ruxtui-menubar-2");
        click(cx, "ruxtui-menu-0-1");
        assert_eq!(*log.borrow(), ["save before"], "the action goes there too");
    }

    #[gpui::test]
    fn alt_and_f10_take_the_focus_and_give_it_back(cx: &mut TestAppContext) {
        on_windows(cx);
        let (log, cx) = show(cx);
        let ask = |cx: &mut VisualTestContext, key| match key {
            "alt" => tap_alt(cx),
            _ => press(cx, key),
        };
        press(cx, "tab");
        for key in ["alt", "f10"] {
            ask(cx, key);
            press(cx, "right enter");
            assert_eq!(opened(cx), Some(1), "{key} goes to the first title");
            ask(cx, key);
            assert_eq!(opened(cx), None, "{key} also leaves an open menu");
            press(cx, "enter");
            assert_eq!(log.take(), ["before"], "{key}");

            ask(cx, key);
            ask(cx, key);
            press(cx, "enter");
            assert_eq!(log.take(), ["before"], "{key} again");
            ask(cx, key);
            press(cx, "escape enter");
            assert_eq!(log.take(), ["before"], "Escape after {key}");
        }
        tap_alt(cx);
        press(cx, "tab shift-tab escape enter");
        assert_eq!(opened(cx), Some(0), "the way back ends when Tab leaves");
    }

    #[gpui::test]
    fn alt_with_something_else_is_not_for_the_bar(cx: &mut TestAppContext) {
        on_windows(cx);
        let (log, cx) = show(cx);
        let at = point(px(500.), px(300.));
        let hold = |cx: &mut VisualTestContext| cx.simulate_modifiers_change(Modifiers::alt());
        let uses: [(&str, UseAlt); 5] = [
            ("click", &|cx| {
                hold(cx);
                cx.simulate_click(at, Modifiers::alt());
                cx.simulate_mouse_move(at, None, Modifiers::alt());
            }),
            ("drag", &|cx| {
                cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
                hold(cx);
                cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::alt());
                cx.simulate_event(MouseUpEvent {
                    position: at,
                    modifiers: Modifiers::alt(),
                    button: MouseButton::Left,
                    click_count: 1,
                });
            }),
            ("key", &|cx| {
                hold(cx);
                cx.simulate_keystrokes("alt-x");
            }),
            ("another window", &|cx| {
                hold(cx);
                cx.deactivate_window();
                cx.simulate_modifiers_change(Modifiers::none());
                cx.update(|window, _| window.activate_window());
                cx.run_until_parked();
            }),
            ("resize", &|cx| {
                hold(cx);
                cx.simulate_resize(size(px(900.), px(700.)));
                cx.run_until_parked();
            }),
        ];
        press(cx, "tab");
        for (name, use_alt) in uses {
            cx.update(|window, cx| {
                window.blur(cx);
                window.focus_next(cx);
            });
            use_alt(cx);
            cx.simulate_modifiers_change(Modifiers::none());
            press(cx, "enter");
            assert_eq!(opened(cx), None, "{name}");
            assert_eq!(log.take(), ["before"], "{name}");
        }
        tap_alt(cx);
        press(cx, "enter");
        assert_eq!(opened(cx), Some(0), "the next one is");
    }

    #[gpui::test]
    fn alt_and_f10_are_left_alone_where_they_mean_something_else(cx: &mut TestAppContext) {
        for (os, target) in [
            (OperatingSystem::Mac, PlatformTarget::Native),
            (OperatingSystem::Windows, PlatformTarget::Web),
        ] {
            on(cx, os, target);
            let (log, cx) = show(cx);
            press(cx, "tab");
            tap_alt(cx);
            press(cx, "f10 enter");
            assert_eq!(opened(cx), None);
            assert_eq!(*log.borrow(), ["before"]);
        }
        on_windows(cx);
        cx.update(|cx| cx.bind_keys([gpui::KeyBinding::new("f10", Save, None)]));
        let (log, cx) = show(cx);
        press(cx, "tab f10 enter shift-f10 enter");
        assert_eq!(opened(cx), None);
        assert_eq!(*log.borrow(), ["save before", "before", "before"]);
    }

    #[gpui::test]
    fn layers_keep_the_keyboard(cx: &mut TestAppContext) {
        on_windows(cx);
        let in_dialog = Rc::new(Cell::new(false));
        let shows_dialog = in_dialog.clone();
        let log = Log::default();
        let shared = log.clone();
        let cx = draw(cx, move || {
            let chosen = shared.clone();
            let other = MenuList::new().item(action("Other", &shared));
            div()
                .w(px(600.))
                .child(DropdownMenu::new("other", Button::new("open", "Open")).menu(other))
                .child(menubar(&shared))
                .child(
                    Dialog::new("dialog", "Dialog")
                        .open(shows_dialog.get())
                        .child(
                            Button::new("inside", "Inside")
                                .on_click(move |_, _, _| chosen.borrow_mut().push("inside".into())),
                        ),
                )
        });
        press(cx, "tab enter");
        tap_alt(cx);
        press(cx, "f10 enter");
        assert_eq!(log.take(), ["Other"]);

        in_dialog.set(true);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        tap_alt(cx);
        press(cx, "f10 enter");
        assert_eq!(log.take(), ["inside"]);
        assert_eq!(opened(cx), None);
    }

    #[gpui::test]
    fn a_menu_without_items_does_not_open(cx: &mut TestAppContext) {
        on_windows(cx);
        let log = Log::default();
        let shared = log.clone();
        let cx = draw(cx, move || {
            Menubar::new("menus", "Application")
                .menu("File", MenuList::new().item(action("Open", &shared)))
                .menu("Edit", MenuList::new())
        });
        press(cx, "tab enter right");
        assert!(cx.debug_bounds("ruxtui-menu-0").is_none());
        press(cx, "down right down enter");
        assert_eq!(*log.borrow(), ["Open"], "the focus went to its title");
    }

    #[gpui::test]
    fn an_empty_bar_takes_no_keys(cx: &mut TestAppContext) {
        on_windows(cx);
        let cx = draw(cx, || Menubar::new("menus", "Application"));
        press(cx, "tab f10");
        tap_alt(cx);
        assert!(cx.update(|window, cx| window.focused(cx)).is_none());
    }

    #[gpui::test]
    fn works_over_an_area_that_takes_presses(cx: &mut TestAppContext) {
        let presses = Rc::new(Cell::new(0));
        let count = presses.clone();
        let cx = draw(cx, move || {
            let count = count.clone();
            div()
                .w(px(600.))
                .flex()
                .on_mouse_down(MouseButton::Left, move |_, _, _| count.set(count.get() + 1))
                .child(menubar(&Log::default()).border_0())
        });
        click(cx, "ruxtui-menubar-1");
        assert_eq!(opened(cx), Some(1));
        assert_eq!(presses.get(), 0);
        cx.simulate_click(point(px(500.), px(10.)), Modifiers::default());
        assert_eq!(opened(cx), None);
        assert_eq!(presses.get(), 1);
    }

    #[gpui::test]
    fn keeps_its_measurements(cx: &mut TestAppContext) {
        for theme in [Theme::light(), Theme::dark()] {
            let cx = draw(cx, || menubar(&Log::default()));
            cx.update(|_, cx| theme.apply(cx));
            press(cx, "tab enter");
            let bar = cx.debug_bounds("subject").unwrap();
            let file = cx.debug_bounds("ruxtui-menubar-0").unwrap();
            let edit = cx.debug_bounds("ruxtui-menubar-1").unwrap();
            assert_eq!(bar.size.height, px(32.));
            assert_eq!(file.size.height, px(24.));
            assert_eq!(file.origin, bar.origin + point(px(4.), px(4.)));
            assert_eq!(edit.left() - file.right(), px(2.));
            assert_eq!(size_of(cx, "ruxtui-menu-0").0, 144.);
        }
    }

    #[gpui::test]
    fn screen_readers_get_the_bar_and_its_titles(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        press(cx, "tab tab enter");
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        for expected in [
            "\"MenuBar\"",
            "\"Application\"",
            "\"MenuItem\"",
            "\"Edit\"",
            "\"Menu\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
    }
}
