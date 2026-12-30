//! Menus: what they list, and the open menu with its submenus.
//!
//! [`MenuList`] and [`MenuEntry`] describe a menu, whatever opens it. [`Menu`] is the
//! behavior behind it. A component keeps one, opens it when it has to, and adds
//! [`Menu::layer`] next to its target. The target can be a point: empty bounds, in an
//! element placed at that point. In a bar, [`Menu::in_bar`] tells how the user leaves it.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Axis, Bounds, ClickEvent, Context, Div, ElementId, Entity, FocusHandle,
    IntoElement, KeyDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, Role, ScrollHandle,
    SharedString, Stateful, Styled, Task, Toggled, Window, canvas, div, point, prelude::*, px,
    rems,
};

use super::{
    Icon, IconName, Separator, focus, kbd,
    overlay::{self, Align, Placement, Side},
    presence, scroll_area,
};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{TextToken as _, space, text, weight},
};

const MIN_WIDTH: f32 = 128.;
/// Least width of a menu that has no trigger to match: one at a point or in a bar.
const MIN_WIDTH_ALONE: f32 = 144.;
const MAX_WIDTH: f32 = 320.;
const MIN_HEIGHT: f32 = 64.;
const PADDING: f32 = 4.;

/// Pause of the pointer on an item that opens its submenu.
const HOVER_DELAY: Duration = Duration::from_millis(100);
/// Pause of the pointer on its way to a submenu that means it is not going there.
const AIM_TIMEOUT: Duration = Duration::from_millis(300);
/// The way to a submenu starts a bit before the pointer, so that the first pixels count
/// even if they go straight up or down.
const AIM_SLACK: f32 = 5.;
/// Pause after which typing starts another search.
const TYPING_TIMEOUT: Duration = Duration::from_millis(1000);

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

enum Kind {
    Action,
    Checkbox(bool),
    Radio(bool),
    Submenu(MenuList),
}

/// One item of a [`MenuList`].
///
/// ```
/// # use ruxtui::{IconName, MenuEntry};
/// MenuEntry::new("Duplicate")
///     .icon(IconName::Copy)
///     .shortcut("secondary-d")
///     .on_click(|_, _window, _cx| println!("duplicated"));
/// MenuEntry::checkbox("Show grid", true)
///     .on_click(|_, _window, _cx| println!("the caller hides it"));
/// ```
pub struct MenuEntry {
    label: SharedString,
    kind: Kind,
    icon: Option<IconName>,
    shortcut: Option<SharedString>,
    disabled: bool,
    destructive: bool,
    on_click: Option<ClickHandler>,
}

impl MenuEntry {
    fn with_kind(label: impl Into<SharedString>, kind: Kind) -> Self {
        Self {
            label: label.into(),
            kind,
            icon: None,
            shortcut: None,
            disabled: false,
            destructive: false,
            on_click: None,
        }
    }

    /// Creates an item that runs an action.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self::with_kind(label, Kind::Action)
    }

    /// Creates an item that turns something on and off. The caller keeps the value and
    /// changes it in [`on_click`](Self::on_click).
    pub fn checkbox(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::with_kind(label, Kind::Checkbox(checked))
    }

    /// Creates one of several options of which one is selected. The caller keeps the
    /// selection and changes it in [`on_click`](Self::on_click).
    pub fn radio(label: impl Into<SharedString>, selected: bool) -> Self {
        Self::with_kind(label, Kind::Radio(selected))
    }

    /// Creates an item that opens another menu to its side.
    pub fn submenu(label: impl Into<SharedString>, menu: MenuList) -> Self {
        Self::with_kind(label, Kind::Submenu(menu))
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows a shortcut, written as in [`Kbd::shortcut`](super::Kbd::shortcut). The
    /// application binds the keys.
    pub fn shortcut(mut self, binding: impl Into<SharedString>) -> Self {
        self.shortcut = Some(binding.into());
        self
    }

    /// When disabled, it takes no clicks and the keyboard skips it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks an action that deletes or cannot be undone.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    /// Called on click, or on Enter or Space. The menu is already closed, and focus is
    /// back where it was. An item with a submenu opens it instead.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn list(&self) -> Option<&MenuList> {
        match &self.kind {
            Kind::Submenu(list) => Some(list),
            _ => None,
        }
    }

    /// Whether it is on, for an item that can be.
    fn checked(&self) -> Option<bool> {
        match self.kind {
            Kind::Checkbox(checked) | Kind::Radio(checked) => Some(checked),
            Kind::Action | Kind::Submenu(_) => None,
        }
    }
}

enum Row {
    Entry(MenuEntry),
    Group(SharedString),
    Separator,
}

/// The items of a menu, in groups.
///
/// ```
/// # use ruxtui::{MenuEntry, MenuList};
/// MenuList::new()
///     .item(MenuEntry::new("Rename"))
///     .item(MenuEntry::submenu(
///         "Move to",
///         MenuList::new().items(["Drafts", "Archive"].map(MenuEntry::new)),
///     ))
///     .separator()
///     .item(MenuEntry::new("Delete").destructive(true));
/// ```
#[derive(Default)]
pub struct MenuList {
    rows: Vec<Row>,
}

impl MenuList {
    /// Creates an empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an item.
    pub fn item(mut self, item: MenuEntry) -> Self {
        self.rows.push(Row::Entry(item));
        self
    }

    /// Adds several items. An `Option` adds one or none.
    pub fn items(mut self, items: impl IntoIterator<Item = MenuEntry>) -> Self {
        self.rows.extend(items.into_iter().map(Row::Entry));
        self
    }

    /// Starts a group with a heading. It goes on until the next group or separator.
    pub fn group(mut self, label: impl Into<SharedString>) -> Self {
        self.rows.push(Row::Group(label.into()));
        self
    }

    /// Adds a line between items.
    pub fn separator(mut self) -> Self {
        self.rows.push(Row::Separator);
        self
    }

    fn entry(&self, index: usize) -> Option<&MenuEntry> {
        match self.rows.get(index) {
            Some(Row::Entry(entry)) => Some(entry),
            _ => None,
        }
    }

    /// Items that can be reached, with their row.
    fn enabled(&self) -> impl DoubleEndedIterator<Item = (usize, &MenuEntry)> + Clone {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| match row {
                Row::Entry(entry) if !entry.disabled => Some((index, entry)),
                _ => None,
            })
    }

    fn first(&self) -> Option<usize> {
        self.enabled().next().map(|(index, _)| index)
    }

    fn last(&self) -> Option<usize> {
        self.enabled().next_back().map(|(index, _)| index)
    }

    fn after(&self, active: Option<usize>) -> Option<usize> {
        self.enabled()
            .map(|(index, _)| index)
            .find(|index| Some(*index) > active)
            .or_else(|| self.first())
    }

    fn before(&self, active: Option<usize>) -> Option<usize> {
        self.enabled()
            .map(|(index, _)| index)
            .rfind(|index| Some(*index) < active)
            .or_else(|| self.last())
    }

    /// The next item that starts with what was typed. The same letter again goes to the
    /// next item, and a longer text can stay on the active one.
    fn starting_with(&self, typed: &str, active: Option<usize>) -> Option<usize> {
        let typed = typed.to_lowercase();
        let mut letters = typed.chars();
        let first = letters.next()?;
        let repeated = letters.all(|letter| letter == first);
        let prefix = if repeated {
            first.to_string()
        } else {
            typed.clone()
        };
        let matches = self
            .enabled()
            .filter(|(_, entry)| entry.label.to_lowercase().starts_with(&prefix))
            .map(|(index, _)| index);
        matches
            .clone()
            .find(|index| Some(*index) > active || (!repeated && Some(*index) == active))
            .or_else(|| matches.clone().next())
    }
}

/// Which item is active when a menu opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    /// For the mouse, which has its own place.
    Nothing,
    First,
    Last,
}

impl Start {
    fn item(self, list: &MenuList) -> Option<usize> {
        match self {
            Self::Nothing => None,
            Self::First => list.first(),
            Self::Last => list.last(),
        }
    }
}

/// How the user leaves a menu of a bar. Escape is not here: it goes back to the title,
/// like in any other menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Exit {
    /// To the menu before it. This one is still open.
    Previous,
    /// To the menu after it. This one is still open.
    Next,
    /// Back to the application, after a choice or a press outside. It is already closed.
    Done,
}

type ExitHandler = Rc<dyn Fn(Exit, &mut Window, &mut App)>;

struct Level {
    /// Every menu has its own, since a submenu is not inside the first menu for screen
    /// readers: they only follow the active item of the menu that has the focus.
    focus: FocusHandle,
    /// Row the keyboard or the mouse is on.
    active: Option<usize>,
    scroll: ScrollHandle,
    /// Whether the active row still has to be scrolled into view.
    reveal: bool,
}

impl Level {
    fn new(active: Option<usize>, cx: &App) -> Self {
        Self {
            focus: cx.focus_handle(),
            active,
            scroll: ScrollHandle::new(),
            reveal: true,
        }
    }
}

/// Place of an item: how many menus are under its own, and its row.
type Place = (usize, usize);

struct State {
    /// What had the focus when it opened.
    opener: Option<FocusHandle>,
    /// The open menus. Each one belongs to the active item of the one before it, and only
    /// the last one can have no active item. Empty while the menu is closed.
    levels: Vec<Level>,
    /// Item under the pointer that becomes active if the pointer stays on it.
    pending: Option<(Place, Task<()>)>,
    /// Last position of the pointer on the item that opened the last submenu.
    aim: Option<Point<Pixels>>,
    typed: String,
    forget_typed: Option<Task<()>>,
}

impl State {
    /// Menu that gets the keys. A submenu that the mouse opened waits for Right.
    fn depth(&self) -> usize {
        let last = self.levels.len().saturating_sub(1);
        match self.levels.last() {
            Some(level) if level.active.is_none() => last.saturating_sub(1),
            _ => last,
        }
    }

    /// Whether one of the menus has the focus.
    fn has_focus(&self, window: &Window) -> bool {
        self.levels
            .iter()
            .any(|level| level.focus.is_focused(window))
    }

    fn activate(&mut self, depth: usize, active: Option<usize>, reveal: bool) {
        self.levels.truncate(depth + 1);
        if let Some(level) = self.levels.get_mut(depth) {
            level.active = active;
            level.reveal = reveal;
        }
        self.pending = None;
    }

    fn push(&mut self, level: Level) {
        self.levels.push(level);
        self.pending = None;
    }

    /// Whether the pointer moves from the item of the last submenu towards that submenu.
    fn aims_at_submenu(&self, depth: usize, pointer: Point<Pixels>) -> bool {
        match (self.aim, self.levels.get(depth + 1)) {
            (Some(from), Some(submenu)) => is_heading_to(from, pointer, submenu.scroll.bounds()),
            _ => false,
        }
    }
}

/// Whether `to` is in the triangle between `from` and the near side of `target`.
fn is_heading_to(from: Point<Pixels>, to: Point<Pixels>, target: Bounds<Pixels>) -> bool {
    let (edge, slack) = if target.center().x > from.x {
        (target.left(), px(-AIM_SLACK))
    } else {
        (target.right(), px(AIM_SLACK))
    };
    let start = point(from.x + slack, from.y);
    let way = edge - start.x;
    if way == px(0.) {
        return false;
    }
    let progress = (to.x - start.x) / way;
    let top = start.y + (target.top() - start.y) * progress;
    let bottom = start.y + (target.bottom() - start.y) * progress;
    progress > 0. && progress <= 1. && to.y >= top && to.y <= bottom
}

/// A menu that something opens.
#[derive(Clone)]
pub(super) struct Menu {
    state: Entity<State>,
    list: Rc<MenuList>,
    on_exit: Option<ExitHandler>,
}

impl Menu {
    /// Behavior of the menu `id`, which starts closed and outlives the frame.
    pub fn new(id: &ElementId, list: MenuList, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state((id.clone(), "menu"), cx, |_, _| State {
            opener: None,
            levels: Vec::new(),
            pending: None,
            aim: None,
            typed: String::new(),
            forget_typed: None,
        });
        let menu = Self {
            state,
            list: Rc::new(list),
            on_exit: None,
        };
        menu.drop_stale_levels(window, cx);
        menu
    }

    /// Makes it a menu of a bar.
    pub fn in_bar(mut self, on_exit: impl Fn(Exit, &mut Window, &mut App) + 'static) -> Self {
        self.on_exit = Some(Rc::new(on_exit));
        self
    }

    fn exit(&self, exit: Exit, window: &mut Window, cx: &mut App) {
        if let Some(on_exit) = &self.on_exit {
            on_exit(exit, window, cx);
        }
    }

    fn finish(&self, window: &mut Window, cx: &mut App) {
        self.close(window, cx);
        self.exit(Exit::Done, window, cx);
    }

    /// The caller may have removed or disabled what was active.
    fn drop_stale_levels(&self, window: &mut Window, cx: &mut App) {
        self.update(window, cx, |state, _| {
            let mut list = &*self.list;
            for depth in 0..state.levels.len() {
                let entry = state.levels[depth]
                    .active
                    .and_then(|index| list.entry(index))
                    .filter(|entry| !entry.disabled);
                if entry.is_none() {
                    state.levels[depth].active = None;
                }
                match entry.and_then(MenuEntry::list) {
                    Some(submenu) => list = submenu,
                    None => return state.levels.truncate(depth + 1),
                }
            }
        });
    }

    /// Changes the open menus and keeps the focus on the one that gets the keys.
    fn update<R>(
        &self,
        window: &mut Window,
        cx: &mut App,
        change: impl FnOnce(&mut State, &mut Context<State>) -> R,
    ) -> R {
        let had_focus = self.state.read(cx).has_focus(window);
        let result = self.state.update(cx, change);
        let state = self.state.read(cx);
        if had_focus && let Some(level) = state.levels.get(state.depth()) {
            let focus = level.focus.clone();
            window.focus(&focus, cx);
        }
        result
    }

    pub fn is_open(&self, cx: &App) -> bool {
        !self.state.read(cx).levels.is_empty()
    }

    /// Opens the menu, unless it has no items, and moves the focus to it.
    pub fn open(&self, start: Start, window: &mut Window, cx: &mut App) {
        if self.list.rows.is_empty() {
            return;
        }
        let opener = window.focused(cx);
        let focus = self.state.update(cx, |state, cx| {
            state.opener = opener;
            state.typed.clear();
            state.levels.clear();
            let level = Level::new(start.item(&self.list), cx);
            let focus = level.focus.clone();
            state.push(level);
            cx.notify();
            focus
        });
        window.focus(&focus, cx);
    }

    /// Opens or closes the menu when its trigger is clicked. The keyboard starts on the
    /// first item, and the mouse on none.
    pub fn toggle(&self, event: &ClickEvent, window: &mut Window, cx: &mut App) {
        if self.is_open(cx) {
            return self.close(window, cx);
        }
        let start = match event {
            ClickEvent::Keyboard(_) => Start::First,
            _ => Start::Nothing,
        };
        self.open(start, window, cx);
    }

    /// Closes the menu. The focus goes back at once, and not in the next frame, so that a
    /// dialog opened by an item gives it back to the same place.
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        let had_focus = self.state.read(cx).has_focus(window);
        let opener = self.state.update(cx, |state, cx| {
            state.levels.clear();
            state.pending = None;
            state.forget_typed = None;
            cx.notify();
            state.opener.take()
        });
        if let Some(opener) = opener
            && had_focus
        {
            window.focus(&opener, cx);
        }
    }

    fn leave(&self, step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
        self.close(window, cx);
        presence::step_focus(step, window, cx);
        focus::reveal(window, cx);
    }

    /// The menu at `depth`, following the active items.
    fn list_at(&self, depth: usize, cx: &App) -> Option<&MenuList> {
        let mut list = &*self.list;
        for level in self.state.read(cx).levels.get(..depth)? {
            list = list.entry(level.active?)?.list()?;
        }
        Some(list)
    }

    fn entry_at(&self, (depth, index): Place, cx: &App) -> Option<&MenuEntry> {
        self.list_at(depth, cx)?
            .entry(index)
            .filter(|entry| !entry.disabled)
    }

    fn activate(
        &self,
        depth: usize,
        active: Option<usize>,
        reveal: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.update(window, cx, |state, cx| {
            state.activate(depth, active, reveal);
            cx.notify();
        });
    }

    /// Makes the item active and opens its submenu. Does nothing for other items.
    fn open_submenu(&self, place: Place, start: Start, window: &mut Window, cx: &mut App) {
        let Some(list) = self.entry_at(place, cx).and_then(MenuEntry::list) else {
            return;
        };
        let active = start.item(list);
        self.update(window, cx, |state, cx| {
            state.activate(place.0, Some(place.1), start != Start::Nothing);
            state.push(Level::new(active, cx));
            cx.notify();
        });
    }

    fn choose(
        &self,
        place: Place,
        keep_open: bool,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(entry) = self.entry_at(place, cx) else {
            return;
        };
        if entry.list().is_some() {
            let start = match event {
                ClickEvent::Keyboard(_) => Start::First,
                _ => Start::Nothing,
            };
            return self.open_submenu(place, start, window, cx);
        }
        let on_click = entry.on_click.clone();
        if !keep_open {
            self.finish(window, cx);
        }
        if let Some(on_click) = on_click {
            on_click(event, window, cx);
        }
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return;
        }
        let state = self.state.read(cx);
        let depth = state.depth();
        let menus = state.levels.len();
        let Some(level) = state.levels.get(depth) else {
            return;
        };
        let active = level.active;
        let Some(list) = self.list_at(depth, cx) else {
            return;
        };
        let key = keystroke.key.as_str();
        if key == "f10" && self.on_exit.is_some() {
            // The bar takes it.
            return;
        }
        cx.stop_propagation();
        if key == "space" && self.type_letters(" ", window, cx) {
            return;
        }
        match key {
            "up" => self.activate(depth, list.before(active), true, window, cx),
            "down" => self.activate(depth, list.after(active), true, window, cx),
            "home" => self.activate(depth, list.first(), true, window, cx),
            "end" => self.activate(depth, list.last(), true, window, cx),
            "right" => match active {
                Some(index) if list.entry(index).is_some_and(|e| e.list().is_some()) => {
                    self.open_submenu((depth, index), Start::First, window, cx);
                }
                _ => self.exit(Exit::Next, window, cx),
            },
            "left" if depth > 0 => self.close_submenu(depth, window, cx),
            "left" => self.exit(Exit::Previous, window, cx),
            "escape" if menus > 1 => self.close_submenu(menus - 1, window, cx),
            "escape" => self.close(window, cx),
            "enter" | "space" => {
                if let Some(index) = active {
                    let checkable = list.entry(index).is_some_and(|e| e.checked().is_some());
                    let keep_open = key == "space" && checkable;
                    let event = ClickEvent::default();
                    self.choose((depth, index), keep_open, &event, window, cx);
                }
            }
            _ => {
                let letters = keystroke.key_char.as_deref().unwrap_or(key);
                if letters.chars().count() == 1 {
                    self.type_letters(letters, window, cx);
                }
            }
        }
    }

    /// Closes the menu at `depth`, and stays on the item that opened it.
    fn close_submenu(&self, depth: usize, window: &mut Window, cx: &mut App) {
        self.update(window, cx, |state, cx| {
            state.levels.truncate(depth);
            state.pending = None;
            cx.notify();
        });
    }

    /// Adds to the text that was typed and goes to the item that starts with it. A space
    /// only counts in the middle of a name, since it also chooses. Returns whether an item
    /// matched.
    fn type_letters(&self, letters: &str, window: &mut Window, cx: &mut App) -> bool {
        let state = self.state.read(cx);
        if letters == " " && state.typed.is_empty() {
            return false;
        }
        let depth = state.depth();
        let active = state.levels.get(depth).and_then(|level| level.active);
        let typed = format!("{}{letters}", state.typed);
        let Some(index) = self
            .list_at(depth, cx)
            .and_then(|list| list.starting_with(&typed, active))
        else {
            return false;
        };
        let menu = self.clone();
        let forget = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(TYPING_TIMEOUT).await;
            // Only fails if the window has just been closed.
            let _ = cx.update(|_, cx| menu.state.update(cx, |state, _| state.typed.clear()));
        });
        self.update(window, cx, |state, cx| {
            state.typed = typed;
            state.forget_typed = Some(forget);
            state.activate(depth, Some(index), true);
            cx.notify();
        });
        true
    }

    fn on_pointer(&self, place: Place, pointer: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let (depth, index) = place;
        let entry = self.entry_at(place, cx);
        let has_submenu = entry.is_some_and(|entry| entry.list().is_some());
        let target = entry.map(|_| index);
        let state = self.state.read(cx);
        let Some(level) = state.levels.get(depth) else {
            return;
        };
        if level.active != target {
            if state.aims_at_submenu(depth, pointer) {
                return self.settle_after(AIM_TIMEOUT, place, window, cx);
            }
            self.activate(depth, target, false, window, cx);
        }
        if !has_submenu {
            return;
        }
        let waiting = matches!(&self.state.read(cx).pending, Some((other, _)) if *other == place);
        let is_open = self.update(window, cx, |state, cx| {
            state.aim = Some(pointer);
            let Some(submenu) = state.levels.get(depth + 1) else {
                return false;
            };
            // Back from the submenu, or from another item on the way to it.
            state.pending = None;
            if submenu.active.is_some() {
                state.activate(depth + 1, None, false);
                cx.notify();
            }
            true
        });
        if !is_open && !waiting {
            self.settle_after(HOVER_DELAY, place, window, cx);
        }
    }

    /// Makes the item active, with its submenu open, if the pointer stays on it.
    fn settle_after(&self, delay: Duration, place: Place, window: &mut Window, cx: &mut App) {
        let menu = self.clone();
        let task = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(delay).await;
            // Only fails if the window has just been closed.
            let _ = cx.update(|window, cx| {
                let target = menu.entry_at(place, cx).map(|_| place.1);
                menu.activate(place.0, target, false, window, cx);
                menu.open_submenu(place, Start::Nothing, window, cx);
            });
        });
        self.state
            .update(cx, |state, _| state.pending = Some((place, task)));
    }

    fn on_pointer_left(&self, place: Place, cx: &mut App) {
        self.state.update(cx, |state, _| {
            if matches!(&state.pending, Some((other, _)) if *other == place) {
                state.pending = None;
            }
        });
    }

    /// The open menu next to `target`, or `None` while it is closed. It goes where
    /// [`overlay::popup`] goes. Screen readers announce `label`.
    pub fn layer(
        &self,
        target: Bounds<Pixels>,
        placement: Placement,
        label: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Div> {
        if !self.is_open(cx) {
            return None;
        }
        let keys = self.clone();
        let leave = |step: fn(&mut Window, &mut App)| {
            let menu = self.clone();
            move |window: &mut Window, cx: &mut App| menu.leave(step, window, cx)
        };
        let (next, previous) = (leave(Window::focus_next), leave(Window::focus_prev));
        let min_width = if target.is_empty() || self.on_exit.is_some() {
            px(MIN_WIDTH_ALONE)
        } else {
            target.size.width.max(px(MIN_WIDTH))
        };
        let content = self
            .surface(0, &self.list, label, window, cx)
            .min_w(min_width)
            .max_h(max_height(placement, target, window))
            .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx));
        let close = self.clone();
        Some(overlay::popup(
            target,
            placement,
            move |window, cx| close.finish(window, cx),
            content,
        ))
    }

    fn surface(
        &self,
        depth: usize,
        list: &MenuList,
        label: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let level = &self.state.read(cx).levels[depth];
        let (focus, scroll) = (level.focus.clone(), level.scroll.clone());
        focus::track(overlay::surface(cx).id(("menu", depth)), &focus, cx)
            .role(Role::Menu)
            .aria_label(label)
            .debug_selector(move || format!("ruxtui-menu-{depth}"))
            // The focus follows the active item, not the presses.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .max_w(px(MAX_WIDTH))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .p(px(PADDING))
            .children(self.rows(depth, list, window, cx))
    }

    fn rows(
        &self,
        depth: usize,
        list: &MenuList,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let count = list
            .rows
            .iter()
            .filter(|row| matches!(row, Row::Entry(_)))
            .count();
        let mut position = 0;
        let mut rows = Vec::new();
        let mut group: Option<Stateful<Div>> = None;
        for (index, row) in list.rows.iter().enumerate() {
            match row {
                Row::Entry(entry) => {
                    position += 1;
                    let item = self
                        .item((depth, index), entry, cx)
                        .aria_position_in_set(position)
                        .aria_size_of_set(count);
                    let item = self.with_submenu((depth, index), entry, item, window, cx);
                    group = match group {
                        Some(group) => Some(group.child(item)),
                        None => {
                            rows.push(item);
                            None
                        }
                    };
                }
                Row::Group(label) => {
                    rows.extend(group.take().map(IntoElement::into_any_element));
                    group = Some(heading(index, label.clone(), cx));
                }
                Row::Separator => {
                    rows.extend(group.take().map(IntoElement::into_any_element));
                    let line = Separator::horizontal().my(space::XS).mx(px(-PADDING));
                    rows.push(line.w_auto().into_any_element());
                }
            }
        }
        rows.extend(group.map(IntoElement::into_any_element));
        rows
    }

    fn item(&self, place: Place, entry: &MenuEntry, cx: &App) -> Stateful<Div> {
        let (depth, index) = place;
        let state = self.state.read(cx);
        let is_active = state.levels[depth].active == Some(index);
        let has_keys = state.depth() == depth;
        let submenu_open = is_active && state.levels.len() > depth + 1;
        let is_submenu = entry.list().is_some();
        let checked = entry.checked();
        let shortcut = entry
            .shortcut
            .as_ref()
            .map(|binding| kbd::text(binding, cx.platform_info().os));

        let theme = cx.theme();
        let colors = &theme.colors;
        let (fill, color) = if entry.destructive {
            (theme.destructive_tint(), colors.destructive)
        } else {
            (colors.muted, colors.popover_foreground)
        };
        // The muted color misses AA on the active fill.
        let quiet = if is_active || entry.destructive {
            color
        } else {
            colors.muted_foreground
        };
        let (pointer, left, click) = (self.clone(), self.clone(), self.clone());
        let reveal = is_active && state.levels[depth].reveal;

        div()
            .id(index)
            .role(match entry.kind {
                Kind::Action | Kind::Submenu(_) => Role::MenuItem,
                Kind::Checkbox(_) => Role::MenuItemCheckBox,
                Kind::Radio(_) => Role::MenuItemRadio,
            })
            .aria_label(entry.label.clone())
            .when(is_submenu, |this| this.aria_expanded(submenu_open))
            .when_some(checked, |this, checked| {
                this.aria_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(shortcut.clone(), |this, keys| this.aria_keyshortcuts(keys))
            .when(is_active && has_keys, |this| this.aria_active_descendant())
            .debug_selector(move || format!("ruxtui-menu-{depth}-{index}"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .py(space::XS)
            .px(px(6.))
            .rounded(theme.radius_sm())
            .text_color(color)
            .when(is_active, |this| this.bg(fill))
            .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                pointer.on_pointer(place, event.position, window, cx);
            })
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    left.on_pointer_left(place, cx);
                }
            })
            .map(|this| {
                if entry.disabled {
                    return this.opacity(0.5);
                }
                this.cursor_pointer().on_click(move |event, window, cx| {
                    click.choose(place, false, event, window, cx);
                })
            })
            .children(entry.icon.map(Icon::new))
            .child(
                div()
                    .flex_auto()
                    .min_w_0()
                    .truncate()
                    .child(entry.label.clone()),
            )
            .when_some(shortcut, |this, keys| {
                this.child(
                    div()
                        .flex_none()
                        .pl(space::MD)
                        .text_token(text::XS)
                        .text_color(quiet)
                        .child(keys),
                )
            })
            .when_some(checked, |this, checked| {
                this.child(
                    div()
                        .flex_none()
                        .size(rems(1.))
                        .when(checked, |this| this.child(Icon::new(IconName::Check))),
                )
            })
            .when(is_submenu, |this| {
                this.child(Icon::new(IconName::ChevronRight))
            })
            .when(reveal, |this| this.child(self.revealer(depth)))
    }

    /// Scrolls the menu just enough to show the item it is in.
    fn revealer(&self, depth: usize) -> impl IntoElement + use<> {
        let state = self.state.clone();
        canvas(
            move |bounds, window, cx| {
                let scroll = state.update(cx, |state, _| {
                    let level = state.levels.get_mut(depth)?;
                    level.reveal = false;
                    Some(level.scroll.clone())
                });
                let Some(scroll) = scroll else {
                    return;
                };
                let target = bounds.dilate(px(PADDING));
                let shift = scroll_area::shift_into_view(target, scroll.bounds(), Axis::Vertical);
                if shift != px(0.) {
                    scroll.set_offset(scroll.offset() + point(px(0.), shift));
                    // This frame has already placed the items.
                    window.defer(cx, |window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// Adds the submenu to the item that has it open.
    fn with_submenu(
        &self,
        place: Place,
        entry: &MenuEntry,
        item: Stateful<Div>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (depth, index) = place;
        let Some(list) = entry.list() else {
            return item.into_any_element();
        };
        let id = ElementId::from(SharedString::from(format!("menu-{depth}-{index}")));
        let (wrapper, bounds) = overlay::trigger(&id, [item.into_any_element()], window, cx);
        let levels = &self.state.read(cx).levels;
        let is_open = levels[depth].active == Some(index) && levels.len() > depth + 1;
        if !is_open {
            return wrapper.flex_none().into_any_element();
        }
        let placement = Placement {
            gap: px(0.),
            ..Placement::new(Side::Right, Align::Start)
        };
        let content = self
            .surface(depth + 1, list, entry.label.clone(), window, cx)
            .min_w(px(MIN_WIDTH))
            .max_h(max_height(placement, bounds, window));
        let content = overlay::appear(content);
        wrapper
            .flex_none()
            .child(overlay::attach(
                bounds,
                placement,
                overlay::POPUP_LAYER,
                content,
            ))
            .into_any_element()
    }
}

fn max_height(placement: Placement, target: Bounds<Pixels>, window: &Window) -> Pixels {
    placement
        .room(target, window.viewport_size().height)
        .max(px(MIN_HEIGHT))
}

fn heading(index: usize, label: SharedString, cx: &App) -> Stateful<Div> {
    div()
        .id(("group", index))
        .role(Role::Group)
        .aria_label(label.clone())
        .flex()
        .flex_col()
        .flex_none()
        .child(
            div()
                .px(px(6.))
                .py(space::XS)
                .text_token(text::XS)
                .font_weight(weight::MEDIUM)
                .text_color(cx.theme().colors.muted_foreground)
                .child(label),
        )
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{IntoElement, Modifiers, RenderOnce, TestAppContext, VisualTestContext, size};

    use super::*;
    use crate::{
        Button, DropdownMenu, Theme,
        components::testing::{click, draw, press, size_of, wait},
    };

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn action(name: &'static str, log: &Log) -> MenuEntry {
        logged(MenuEntry::new(name), name, log)
    }

    fn logged(entry: MenuEntry, name: &'static str, log: &Log) -> MenuEntry {
        let log = log.clone();
        entry.on_click(move |_, window, _| {
            log.borrow_mut().push(name);
            window.refresh();
        })
    }

    /// Rows: 0 to 3 are a group, 5 to 7 can be checked, 9 has a submenu with another one
    /// in its row 1, and 11 is disabled.
    fn list(log: &Log) -> MenuList {
        let grid = !log.borrow().contains(&"Grid");
        let more = MenuList::new().item(action("Copy link", log));
        let share = MenuList::new()
            .item(action("Email", log))
            .item(MenuEntry::submenu("More", more))
            .item(action("Slack", log));
        MenuList::new()
            .group("Create")
            .item(
                action("New file", log)
                    .icon(IconName::File)
                    .shortcut("secondary-n"),
            )
            .item(action("New window", log))
            .item(action("Open", log))
            .separator()
            .item(logged(MenuEntry::checkbox("Grid", grid), "Grid", log))
            .item(logged(MenuEntry::radio("Small", true), "Small", log))
            .item(logged(MenuEntry::radio("Large", false), "Large", log))
            .separator()
            .item(MenuEntry::submenu("Share", share))
            .items([action("Delete", log).destructive(true).shortcut("delete")])
            .item(action("Rename", log).disabled(true))
    }

    fn show(cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
        let log = Log::default();
        let shared = log.clone();
        let cx = draw(cx, move || {
            let next = shared.clone();
            div()
                .flex()
                .child(DropdownMenu::new("menu", Button::new("open", "File")).menu(list(&shared)))
                .child(
                    div().debug_selector(|| "next".into()).child(
                        Button::new("next", "Next")
                            .on_click(move |_, _, _| next.borrow_mut().push("next")),
                    ),
                )
        });
        (log, cx)
    }

    fn is_open(cx: &mut VisualTestContext, depth: usize) -> bool {
        let selector = ["ruxtui-menu-0", "ruxtui-menu-1", "ruxtui-menu-2"][depth];
        cx.debug_bounds(selector).is_some()
    }

    fn move_to(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.run_until_parked();
    }

    fn hover(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
        let center = cx.debug_bounds(selector).expect("painted").center();
        move_to(cx, center);
        center
    }

    #[gpui::test]
    fn arrows_wrap_and_skip_what_cannot_be_chosen(cx: &mut TestAppContext) {
        for (keys, chosen) in [
            ("tab enter enter", "New file"),
            ("tab enter down enter", "New window"),
            ("tab enter down down down enter", "Grid"),
            ("tab enter up enter", "Delete"),
            ("tab enter up down enter", "New file"),
            ("tab enter end enter", "Delete"),
            ("tab enter end home enter", "New file"),
            ("tab enter right left ctrl-down space", "New file"),
        ] {
            let (log, cx) = show(cx);
            press(cx, keys);
            assert_eq!(*log.borrow(), [chosen], "{keys}");
            assert!(!is_open(cx, 0));
        }
    }

    #[gpui::test]
    fn letters_find_an_item(cx: &mut TestAppContext) {
        for (keys, chosen) in [
            ("tab enter o enter", "Open"),
            ("tab enter n enter", "New window"),
            ("tab enter n n enter", "New file"),
            ("tab enter d x enter", "Delete"),
            ("tab enter n e w space w space", "New window"),
            ("tab enter r enter", "New file"),
            ("tab enter shift-l enter", "Large"),
            ("tab enter f1 enter", "New file"),
        ] {
            let (log, cx) = show(cx);
            press(cx, keys);
            assert_eq!(*log.borrow(), [chosen], "{keys}");
        }
    }

    #[gpui::test]
    fn a_pause_starts_another_search(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter s h");
        wait(cx, 1100);
        press(cx, "o enter");
        assert_eq!(*log.borrow(), ["Open"]);
    }

    #[gpui::test]
    fn space_keeps_the_menu_open_on_what_can_be_checked(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter g space");
        assert!(is_open(cx, 0));
        press(cx, "down space down space");
        assert!(is_open(cx, 0));
        press(cx, "enter");
        assert!(!is_open(cx, 0));
        assert_eq!(*log.borrow(), ["Grid", "Small", "Large", "Large"]);
    }

    #[gpui::test]
    fn the_keyboard_goes_in_and_out_of_submenus(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter s h right");
        assert!(is_open(cx, 1) && !is_open(cx, 2));
        press(cx, "down enter");
        assert!(is_open(cx, 2), "Enter also opens one");
        press(cx, "left");
        assert!(is_open(cx, 1) && !is_open(cx, 2));
        press(cx, "right escape");
        assert!(is_open(cx, 1) && !is_open(cx, 2), "Escape closes one");
        press(cx, "escape");
        assert!(is_open(cx, 0) && !is_open(cx, 1));
        press(cx, "left");
        assert!(is_open(cx, 0), "Left stays in the first menu");

        press(cx, "right down right enter");
        assert_eq!(*log.borrow(), ["Copy link"]);
        assert!(!is_open(cx, 0));
        press(cx, "enter escape");
        assert!(!is_open(cx, 0));
        press(cx, "enter");
        assert!(is_open(cx, 0), "focus is back on the button");
    }

    #[gpui::test]
    fn tab_closes_every_menu_and_moves_on(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter s h right tab");
        assert!(!is_open(cx, 0));
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["next"]);
        press(cx, "shift-tab enter shift-tab");
        assert!(!is_open(cx, 0));
        press(cx, "enter");
        assert_eq!(
            *log.borrow(),
            ["next", "next"],
            "backwards, around the page"
        );
    }

    #[gpui::test]
    fn the_mouse_chooses(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter");
        click(cx, "ruxtui-menu-0-11");
        let heading = cx.debug_bounds("ruxtui-menu-0-1").unwrap().origin - point(px(0.), px(8.));
        cx.simulate_click(heading, Modifiers::default());
        assert!(is_open(cx, 0), "a disabled item and a heading do nothing");
        click(cx, "ruxtui-menu-0-3");
        assert!(!is_open(cx, 0));
        press(cx, "enter");
        click(cx, "ruxtui-menu-0-9");
        assert!(is_open(cx, 1), "a click does not wait");
        click(cx, "ruxtui-menu-1-0");
        assert!(!is_open(cx, 0));
        assert_eq!(*log.borrow(), ["Open", "Email"]);
        press(cx, "enter");
        assert!(is_open(cx, 0), "focus is back on the button");
    }

    #[gpui::test]
    fn the_keyboard_goes_on_from_the_pointer(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter");
        hover(cx, "ruxtui-menu-0-5");
        press(cx, "down enter");
        assert_eq!(*log.borrow(), ["Small"]);
        press(cx, "enter");
        hover(cx, "ruxtui-menu-0-3");
        hover(cx, "ruxtui-menu-0-11");
        press(cx, "enter");
        assert!(is_open(cx, 0), "nothing is active over a disabled item");
    }

    #[gpui::test]
    fn a_pause_on_an_item_opens_its_submenu(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter");
        let item = hover(cx, "ruxtui-menu-0-9");
        wait(cx, 60);
        assert!(!is_open(cx, 1));
        move_to(cx, item + point(px(3.), px(0.)));
        wait(cx, 60);
        assert!(is_open(cx, 1), "moving on the item does not start over");

        press(cx, "down up right enter");
        assert!(!is_open(cx, 0));
        assert_eq!(*log.borrow(), ["Email"], "the keys stay in the first menu");
    }

    #[gpui::test]
    fn passing_over_an_item_does_not_open_its_submenu(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        press(cx, "tab enter");
        hover(cx, "ruxtui-menu-0-9");
        hover(cx, "ruxtui-menu-0-10");
        wait(cx, 200);
        assert!(!is_open(cx, 1));
        hover(cx, "ruxtui-menu-0-9");
        move_to(cx, point(px(700.), px(700.)));
        wait(cx, 200);
        assert!(!is_open(cx, 1));
    }

    #[gpui::test]
    fn the_pointer_can_go_to_a_submenu_across_other_items(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter");
        let from = hover(cx, "ruxtui-menu-0-9");
        wait(cx, 150);
        let below = cx.debug_bounds("ruxtui-menu-0-10").unwrap();
        move_to(cx, point(from.x + px(30.), below.top() + px(4.)));
        wait(cx, 200);
        move_to(cx, point(from.x + px(40.), below.top() + px(8.)));
        wait(cx, 200);
        assert!(is_open(cx, 1), "each move gives it more time");
        hover(cx, "ruxtui-menu-1-2");
        wait(cx, 400);
        assert!(is_open(cx, 1));
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["Slack"]);
    }

    #[gpui::test]
    fn a_submenu_closes_when_the_pointer_goes_elsewhere(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter");
        let from = hover(cx, "ruxtui-menu-0-9");
        wait(cx, 150);
        assert!(is_open(cx, 1));
        hover(cx, "ruxtui-menu-0-7");
        assert!(!is_open(cx, 1), "up is not the way to it");

        hover(cx, "ruxtui-menu-0-9");
        wait(cx, 150);
        let below = cx.debug_bounds("ruxtui-menu-0-10").unwrap();
        move_to(cx, point(from.x + px(30.), below.top() + px(4.)));
        assert!(is_open(cx, 1));
        wait(cx, 350);
        assert!(!is_open(cx, 1), "it stopped on the way");
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["Delete"]);
    }

    #[gpui::test]
    fn going_back_to_the_parent_keeps_its_submenu(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "tab enter");
        hover(cx, "ruxtui-menu-0-9");
        wait(cx, 150);
        hover(cx, "ruxtui-menu-1-1");
        wait(cx, 150);
        assert!(is_open(cx, 2));
        hover(cx, "ruxtui-menu-0-9");
        assert!(is_open(cx, 1) && !is_open(cx, 2));
        press(cx, "down enter");
        assert_eq!(*log.borrow(), ["Delete"], "the keys are back in the menu");
    }

    #[test]
    fn the_way_to_a_submenu_is_a_triangle() {
        let from = point(px(100.), px(100.));
        let right = Bounds::new(point(px(195.), px(90.)), size(px(100.), px(200.)));
        let left = Bounds::new(point(px(-95.), px(90.)), size(px(100.), px(200.)));
        let heads = |x: f32, y: f32, target| is_heading_to(from, point(px(x), px(y)), target);
        for (offset, inside) in [
            ((50., 60.), true),
            ((90., 180.), true),
            ((0., 5.), true),
            ((0., 20.), false),
            ((50., 130.), false),
            ((50., -10.), false),
            ((-20., 0.), false),
            ((120., 20.), false),
        ] {
            let (x, y) = offset;
            assert_eq!(heads(100. + x, 100. + y, right), inside, "right {offset:?}");
            assert_eq!(heads(100. - x, 100. + y, left), inside, "left {offset:?}");
        }
        let touching = Bounds::new(point(px(95.), px(90.)), size(px(100.), px(200.)));
        assert!(!heads(100., 110., touching));
    }

    #[gpui::test]
    fn matches_the_measurements_of_shadcn(cx: &mut TestAppContext) {
        for theme in [Theme::light(), Theme::dark()] {
            let (_, cx) = show(cx);
            cx.update(|_, cx| theme.apply(cx));
            press(cx, "tab enter");
            let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
            let item = cx.debug_bounds("ruxtui-menu-0-2").unwrap();
            let separated = cx.debug_bounds("ruxtui-menu-0-5").unwrap();
            assert_eq!(item.size.height, px(28.));
            assert_eq!(item.left() - menu.left(), px(5.), "border and padding");
            // Row 3 and the line are between them.
            assert_eq!(separated.top() - item.bottom(), px(28. + 9.));
            // Border and padding, heading, 9 items and 2 lines.
            assert_eq!(menu.size.height, px(10. + 24. + 9. * 28. + 2. * 9.));

            press(cx, "s h right");
            let parent = cx.debug_bounds("ruxtui-menu-0-9").unwrap();
            let submenu = cx.debug_bounds("ruxtui-menu-1").unwrap();
            assert_eq!(submenu.origin, parent.top_right());
            assert_eq!(submenu.size.width, px(MIN_WIDTH));
        }
    }

    #[gpui::test]
    fn grows_with_its_items_up_to_a_limit(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            let menu = |id, label: &str| {
                DropdownMenu::new(id, Button::new(id, id))
                    .menu(MenuList::new().item(MenuEntry::new(label.to_owned()).shortcut("f2")))
            };
            div()
                .child(menu("some", "Longer than most"))
                .child(menu("lots", &"Longer than the limit ".repeat(9)))
        });
        press(cx, "tab enter");
        let width = size_of(cx, "ruxtui-menu-0").0;
        assert!(width > MIN_WIDTH && width < MAX_WIDTH, "{width}");
        press(cx, "escape tab enter");
        assert_eq!(size_of(cx, "ruxtui-menu-0").0, MAX_WIDTH);
    }

    #[gpui::test]
    fn a_long_menu_scrolls_to_the_active_item(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            let items = (0..60).map(|n| MenuEntry::new(format!("Item {n}")));
            let menu = MenuList::new().group("Items").items(items);
            DropdownMenu::new("long", Button::new("open", "Open")).menu(menu)
        });
        let is_visible = |cx: &mut VisualTestContext, item| {
            wait(cx, 16);
            let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
            let item = cx.debug_bounds(item).unwrap();
            let window = cx.update(|window, _| window.viewport_size().height);
            assert!(menu.bottom() <= window);
            item.top() >= menu.top() && item.bottom() <= menu.bottom()
        };
        press(cx, "tab enter");
        assert!(is_visible(cx, "ruxtui-menu-0-1"));
        assert!(!is_visible(cx, "ruxtui-menu-0-60"));
        press(cx, "end");
        assert!(is_visible(cx, "ruxtui-menu-0-60"));
        press(cx, "down");
        assert!(is_visible(cx, "ruxtui-menu-0-1"));
        press(cx, "escape up");
        assert!(
            is_visible(cx, "ruxtui-menu-0-60"),
            "also when it opens there"
        );
    }

    #[gpui::test]
    fn screen_readers_get_names_states_and_places(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        press(cx, "tab enter s h right");
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        for expected in [
            "\"Menu\"",
            "\"MenuItem\"",
            "\"MenuItemCheckBox\"",
            "\"MenuItemRadio\"",
            "\"Create\"",
            "\"Email\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "the active item of the submenu is announced"
        );
    }

    #[gpui::test]
    fn survives_items_that_go_away(cx: &mut TestAppContext) {
        let items = Rc::new(Cell::new(2));
        let count = items.clone();
        let cx = draw(cx, move || {
            let names = ["First", "Second"].into_iter().take(count.get());
            let menu = MenuList::new().items(names.map(|name| {
                MenuEntry::submenu(name, MenuList::new().item(MenuEntry::new("Inside")))
            }));
            DropdownMenu::new("menu", Button::new("open", "Open")).menu(menu)
        });
        press(cx, "tab up right");
        assert!(is_open(cx, 1));
        items.set(1);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(is_open(cx, 0) && !is_open(cx, 1));
        press(cx, "enter");
        assert!(!is_open(cx, 1), "nothing is active");
        press(cx, "down right");
        assert!(is_open(cx, 1));
    }

    /// What a context menu does: it opens where the pointer is.
    #[derive(gpui::IntoElement)]
    struct AtPointer(Log);

    impl RenderOnce for AtPointer {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let menu = Menu::new(&"area".into(), list(&self.0), window, cx);
            let at = window.use_keyed_state("point", cx, |_, _| Point::<Pixels>::default());
            let position = *at.read(cx);
            let placement = Placement {
                gap: px(0.),
                ..Placement::new(Side::Bottom, Align::Start)
            };
            let layer = menu.layer(Bounds::default(), placement, "Area".into(), window, cx);
            div()
                .id("area")
                .size(px(400.))
                .on_click(move |event, window, cx| {
                    at.update(cx, |at, _| *at = event.position());
                    menu.open(Start::Nothing, window, cx);
                })
                .child(
                    div()
                        .absolute()
                        .left(position.x)
                        .top(position.y)
                        .children(layer),
                )
        }
    }

    #[gpui::test]
    fn can_open_at_a_point(cx: &mut TestAppContext) {
        let log = Log::default();
        let shared = log.clone();
        let cx = draw(cx, move || AtPointer(shared.clone()));
        let at = point(px(120.), px(80.));
        cx.simulate_click(at, Modifiers::default());
        assert_eq!(cx.debug_bounds("ruxtui-menu-0").unwrap().origin, at);
        press(cx, "down enter");
        assert_eq!(*log.borrow(), ["New file"]);
        assert!(!is_open(cx, 0));
        cx.simulate_click(at, Modifiers::default());
        assert!(is_open(cx, 0));
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
        assert!(!is_open(cx, 1));
    }
}
