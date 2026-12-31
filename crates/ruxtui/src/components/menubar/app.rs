//! The menus of the application, described once for every system.

use gpui::{
    Action, App, ElementId, Empty, FocusHandle, Global, IntoElement, Menu, OperatingSystem,
    OwnedMenu, OwnedMenuItem, PlatformTarget, RenderOnce, SharedString, StyleRefinement, Styled,
    Window,
};

use super::{Bar, Menubar, Origin};
use crate::{MenuEntry, MenuList, components::kbd};

#[derive(Default)]
struct AppMenus(Vec<OwnedMenu>);

impl Global for AppMenus {}

/// The menus of the application, where each system has them.
///
/// Describe them once with [`set_menus`](Self::set_menus), and add this bar to the top of
/// the window. On macOS the menus are the ones of the system, at the top of the screen, and
/// the bar shows nothing. On Windows, on Linux and in a browser it is a [`Menubar`].
///
/// Each item runs an action, on the control that has the focus. The item is disabled while
/// nothing there handles the action, and it shows the keys that the application binds to it.
/// Handle with `App::on_action` what has to work wherever the focus is.
/// [`actions`](mod@crate::actions) has the ones of the text fields, for the Edit menu.
///
/// ```
/// use gpui::{App, Menu, MenuItem, OsAction, actions};
/// use ruxtui::{AppMenubar, TitleBar, actions::{Copy, Paste}};
///
/// actions!(notes, [NewFile, Quit]);
///
/// fn setup(cx: &mut App) {
///     cx.on_action(|_: &Quit, cx| cx.quit());
///     AppMenubar::set_menus(
///         [
///             Menu::new("Notes").items([MenuItem::action("Quit", Quit)]),
///             Menu::new("File").items([MenuItem::action("New file", NewFile)]),
///             Menu::new("Edit").items([
///                 MenuItem::os_action("Copy", Copy, OsAction::Copy),
///                 MenuItem::os_action("Paste", Paste, OsAction::Paste),
///             ]),
///         ],
///         cx,
///     );
/// }
///
/// # fn title_bar() -> TitleBar {
/// TitleBar::new("title-bar").child(AppMenubar::new("menus", "Application").border_0())
/// # }
/// # use gpui::prelude::*;
/// ```
#[derive(IntoElement)]
pub struct AppMenubar {
    id: ElementId,
    label: SharedString,
    style: StyleRefinement,
}

impl AppMenubar {
    /// Creates the bar. Screen readers announce `label`. The `id` must be unique in the
    /// window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the menus, in every window. On macOS the first one is the menu of the
    /// application, whatever its name is.
    ///
    /// Use it instead of `App::set_menus`. Bind the keys before it, because macOS reads them here. Call it again when an item
    /// changes, for example to check it.
    pub fn set_menus(menus: impl IntoIterator<Item = Menu>, cx: &mut App) {
        let menus: Vec<_> = menus.into_iter().map(Menu::owned).collect();
        cx.set_menus(menus.iter().map(borrowed));
        // Not every platform keeps them.
        cx.set_global(AppMenus(menus));
        cx.refresh_windows();
    }
}

impl Styled for AppMenubar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// GPUI takes a [`Menu`] and gives back an [`OwnedMenu`], but cannot copy the first one.
fn borrowed(menu: &OwnedMenu) -> Menu {
    use gpui::{MenuItem, OsMenu};
    let items = menu.items.iter().map(|item| match item {
        OwnedMenuItem::Separator => MenuItem::Separator,
        OwnedMenuItem::Submenu(menu) => MenuItem::Submenu(borrowed(menu)),
        OwnedMenuItem::SystemMenu(menu) => MenuItem::SystemMenu(OsMenu {
            name: menu.name.clone(),
            menu_type: menu.menu_type,
        }),
        OwnedMenuItem::Action {
            name,
            action,
            os_action,
            checked,
            disabled,
        } => MenuItem::Action {
            name: name.clone().into(),
            action: action.boxed_clone(),
            os_action: *os_action,
            checked: *checked,
            disabled: *disabled,
        },
    });
    Menu::new(menu.name.clone())
        .items(items)
        .disabled(menu.disabled)
}

fn system_shows_them(cx: &App) -> bool {
    let platform = cx.platform_info();
    platform.target == PlatformTarget::Native && platform.os == OperatingSystem::Mac
}

/// GPUI only knows what handles an action after it draws the window, so the first frame of
/// the bar has no items and asks for another one.
fn was_drawn(id: &ElementId, window: &mut Window, cx: &mut App) -> bool {
    let drawn = window.use_keyed_state((id.clone(), "drawn"), cx, |_, _| false);
    if !*drawn.read(cx) {
        window.defer(cx, move |_, cx| {
            drawn.update(cx, |drawn, cx| {
                *drawn = true;
                cx.notify();
            });
        });
        return false;
    }
    true
}

/// Where the action of an item goes: the control that the user was on before the bar.
struct Target(Option<FocusHandle>);

impl Target {
    fn new(bar: &Bar, window: &Window, cx: &App) -> Self {
        match &bar.0.read(cx).origin {
            Some(Origin(control)) => Self(control.clone()),
            None => Self(window.focused(cx)),
        }
    }

    fn handles(&self, action: &dyn Action, window: &Window, cx: &App) -> bool {
        match &self.0 {
            Some(control) => window.is_action_available_in(action, control, cx),
            None => window.is_action_available(action, cx),
        }
    }

    fn shortcut(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<SharedString> {
        let here = self
            .0
            .as_ref()
            .and_then(|control| window.highest_precedence_binding_for_action_in(action, control));
        let binding = here.or_else(|| {
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            keymap.bindings_for_action(action).next_back().cloned()
        })?;
        let os = cx.platform_info().os;
        let keys: Vec<_> = binding
            .keystrokes()
            .iter()
            .map(|keystroke| SharedString::from(keystroke.inner().unparse(os)))
            .collect();
        match keys.as_slice() {
            [keys] => Some(keys.clone()),
            // Keys pressed one after the other are not a shortcut that an entry can read.
            keys => {
                let names: Vec<_> = keys.iter().map(|keys| kbd::text(keys, os)).collect();
                Some(names.join(" ").into())
            }
        }
    }

    fn entry(&self, item: OwnedMenuItem, window: &Window, cx: &App) -> Option<MenuEntry> {
        match item {
            OwnedMenuItem::Submenu(menu) => {
                let disabled = menu.disabled;
                let list = self.list(menu.items, window, cx);
                Some(MenuEntry::submenu(menu.name, list).disabled(disabled))
            }
            OwnedMenuItem::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } => {
                let entry = if checked {
                    MenuEntry::checkbox(name, true)
                } else {
                    MenuEntry::new(name)
                };
                let entry = match self.shortcut(action.as_ref(), window, cx) {
                    Some(keys) => entry.shortcut(keys),
                    None => entry,
                };
                Some(
                    entry
                        .disabled(disabled || !self.handles(action.as_ref(), window, cx))
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(action.boxed_clone(), cx);
                        }),
                )
            }
            // Only macOS has menus of its own, such as Services.
            OwnedMenuItem::Separator | OwnedMenuItem::SystemMenu(_) => None,
        }
    }

    fn list(&self, items: Vec<OwnedMenuItem>, window: &Window, cx: &App) -> MenuList {
        let mut list = MenuList::new();
        let (mut has_items, mut separated) = (false, false);
        for item in items {
            if matches!(item, OwnedMenuItem::Separator) {
                separated = has_items;
                continue;
            }
            let Some(entry) = self.entry(item, window, cx) else {
                continue;
            };
            // Here and not at the separator, because what comes after it may not show.
            if std::mem::take(&mut separated) {
                list = list.separator();
            }
            list = list.item(entry);
            has_items = true;
        }
        list
    }
}

impl RenderOnce for AppMenubar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let menus = cx.try_global::<AppMenus>().map(|menus| menus.0.clone());
        let menus = menus.unwrap_or_default();
        if menus.is_empty() || system_shows_them(cx) {
            return Empty.into_any_element();
        }
        // The state of the bar that is drawn below, which has the same id.
        let origin = Bar::new(&self.id, window, cx);
        let target = was_drawn(&self.id, window, cx).then(|| Target::new(&origin, window, cx));
        let mut bar = Menubar::new(self.id, self.label);
        for menu in menus {
            let list = match &target {
                Some(target) if !menu.disabled => target.list(menu.items, window, cx),
                _ => MenuList::new(),
            };
            bar = bar.menu(menu.name, list);
        }
        bar.style = self.style;
        // As a child it would not share the state with this one.
        bar.render(window, cx).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{
        KeyBinding, MenuItem, OsAction, PlatformInfo, SystemMenuType, TestAppContext,
        VisualTestContext, actions, div, prelude::*,
    };

    use super::*;
    use crate::{
        Input,
        actions::{Copy, SelectAll},
        components::testing::{click, draw, press},
    };

    actions!(app_menubar_tests, [New, Open, Save, Never]);

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn on(cx: &mut TestAppContext, os: OperatingSystem, target: PlatformTarget) {
        cx.set_platform_info(PlatformInfo { os, target });
    }

    fn menus() -> [Menu; 3] {
        [
            Menu::new("File").items([
                MenuItem::separator(),
                MenuItem::action("New", New),
                MenuItem::separator(),
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::submenu(
                    Menu::new("More").items([MenuItem::action("Open", Open).checked(true)]),
                ),
                MenuItem::action("Never", Never),
                MenuItem::separator(),
            ]),
            Menu::new("Edit").items([
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Select all", SelectAll, OsAction::SelectAll),
            ]),
            Menu::new("Off")
                .items([MenuItem::action("Save", Save)])
                .disabled(true),
        ]
    }

    /// The bar over a text field. The application handles New, and the page handles Open.
    fn show(cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
        let log = Log::default();
        let input = Rc::new(RefCell::new(None));
        let (shared, field) = (log.clone(), input.clone());
        let cx = draw(cx, move || {
            let open = shared.clone();
            div()
                .on_action(move |_: &Open, _, _| open.borrow_mut().push("open"))
                .child(AppMenubar::new("menus", "Application").border_0())
                .children(field.borrow().clone())
        });
        let new = log.clone();
        cx.update(|_, cx| {
            cx.on_action(move |_: &New, _| new.borrow_mut().push("new"));
            cx.bind_keys([
                KeyBinding::new("ctrl-n", New, None),
                KeyBinding::new("ctrl-k ctrl-o", Open, None),
            ]);
            *input.borrow_mut() = Some(cx.new(|cx| Input::new("Name", cx).default_value("Ana")));
            AppMenubar::set_menus(menus(), cx);
        });
        cx.run_until_parked();
        (log, cx)
    }

    #[gpui::test]
    fn items_run_actions(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Windows, PlatformTarget::Native);
        let (log, cx) = show(cx);
        press(cx, "tab tab");
        click(cx, "ruxtui-menubar-0");
        click(cx, "ruxtui-menu-0-0");
        assert_eq!(*log.borrow(), ["new"]);

        // The separators at the ends and around what does not show are left out, so More
        // is the third row.
        click(cx, "ruxtui-menubar-0");
        assert!(cx.debug_bounds("ruxtui-menu-0-1").is_none());
        press(cx, "down down right enter");
        assert_eq!(*log.borrow(), ["new", "open"]);
    }

    #[gpui::test]
    fn items_reach_the_field_that_the_user_was_on(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Windows, PlatformTarget::Native);
        let (_, cx) = show(cx);
        press(cx, "tab tab");
        click(cx, "ruxtui-menubar-1");
        click(cx, "ruxtui-menu-0-1");
        click(cx, "ruxtui-menubar-1");
        click(cx, "ruxtui-menu-0-0");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("Ana"));
    }

    #[gpui::test]
    fn items_that_nothing_handles_are_disabled(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Windows, PlatformTarget::Native);
        let (_, cx) = show(cx);
        cx.update(|window, cx| {
            let target = Target(None);
            assert!(target.handles(&New, window, cx));
            assert!(!target.handles(&Never, window, cx));
        });
        // Copy needs a field, and the focus is on none.
        click(cx, "ruxtui-menubar-1");
        click(cx, "ruxtui-menu-0-0");
        assert!(cx.debug_bounds("ruxtui-menu-0-0").is_some());
        press(cx, "escape");
        // A disabled menu does not open.
        click(cx, "ruxtui-menubar-2");
        assert!(cx.debug_bounds("ruxtui-menu-0-0").is_none());
    }

    #[gpui::test]
    fn shows_the_keys_of_the_application(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Windows, PlatformTarget::Native);
        let (_, cx) = show(cx);
        cx.update(|window, cx| {
            let keys = |action: &dyn Action| Target(None).shortcut(action, window, cx);
            assert_eq!(keys(&New).as_deref(), Some("ctrl-n"));
            assert_eq!(keys(&Open).as_deref(), Some("Ctrl+K Ctrl+O"));
            assert_eq!(keys(&Never), None);
        });
    }

    #[gpui::test]
    fn the_system_shows_them_on_macos(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Mac, PlatformTarget::Native);
        let (_, cx) = show(cx);
        assert!(cx.debug_bounds("ruxtui-menubar-0").is_none());
        let menus = cx.update(|_, cx| cx.get_menus()).unwrap();
        let names: Vec<_> = menus.iter().map(|menu| menu.name.as_ref()).collect();
        assert_eq!(names, ["File", "Edit", "Off"]);
        assert_eq!(menus[0].items.len(), 8);

        // A page does not reach the menus of the system.
        on(cx, OperatingSystem::Mac, PlatformTarget::Web);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-menubar-0").is_some());
    }

    #[gpui::test]
    fn works_when_the_menus_come_before_the_window(cx: &mut TestAppContext) {
        on(cx, OperatingSystem::Windows, PlatformTarget::Native);
        cx.update(|cx| {
            cx.on_action(|_: &New, _| {});
            AppMenubar::set_menus(menus(), cx);
        });
        let cx = draw(cx, || AppMenubar::new("menus", "Application"));
        click(cx, "ruxtui-menubar-0");
        assert!(cx.debug_bounds("ruxtui-menu-0-0").is_some());
    }

    #[gpui::test]
    fn shows_nothing_without_menus(cx: &mut TestAppContext) {
        let cx = draw(cx, || AppMenubar::new("menus", "Application"));
        assert!(cx.debug_bounds("ruxtui-menubar-0").is_none());
    }
}
