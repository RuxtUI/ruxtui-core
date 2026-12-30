use std::{collections::HashMap, rc::Rc};

use gpui::{
    Along as _, AnyElement, App, Axis, Bounds, ClickEvent, Div, ElementId, Entity, FocusHandle,
    IntoElement, Orientation, ParentElement, Pixels, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Window, canvas, div, prelude::*, px,
};

use super::{
    Align, Button, ButtonVariant, DropdownMenu, IconName, MenuEntry, MenuList, Separator, Side,
    Toggle, Tooltip, focus, kbd,
};
use crate::tokens::{ControlSize, space};

const GROUP_GAP: f32 = 2.;
const SEPARATOR_WIDTH: f32 = 1.;
/// Sums of measured sizes can miss the measured total by a fraction of a pixel.
const ROUNDING: f32 = 0.5;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One action of a [`Toolbar`].
///
/// With an icon it is a square button, with the label in a tooltip. Without one, the
/// button shows the label.
///
/// ```
/// # use ruxtui::{IconName, ToolbarItem};
/// ToolbarItem::new("undo", "Undo")
///     .icon(IconName::Undo)
///     .shortcut("secondary-z")
///     .on_click(|_, _window, _cx| println!("undone"));
/// ToolbarItem::toggle("bold", "Bold", true)
///     .icon(IconName::LetterB)
///     .on_click(|_, _window, _cx| println!("the caller changes the value"));
/// ```
pub struct ToolbarItem {
    id: ElementId,
    label: SharedString,
    pressed: Option<bool>,
    icon: Option<IconName>,
    show_label: bool,
    shortcut: Option<SharedString>,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl ToolbarItem {
    /// Creates a button. The `id` must be unique in the toolbar.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            pressed: None,
            icon: None,
            show_label: false,
            shortcut: None,
            disabled: false,
            on_click: None,
        }
    }

    /// Creates a button that stays pressed. The caller keeps the value and changes it in
    /// [`on_click`](Self::on_click). The `id` must be unique in the toolbar.
    pub fn toggle(id: impl Into<ElementId>, label: impl Into<SharedString>, pressed: bool) -> Self {
        Self {
            pressed: Some(pressed),
            ..Self::new(id, label)
        }
    }

    /// Shows an icon in place of the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows the label next to the icon.
    pub fn show_label(mut self) -> Self {
        self.show_label = true;
        self
    }

    /// Shows a shortcut in the tooltip, written as in
    /// [`Kbd::shortcut`](super::Kbd::shortcut). The application binds the keys.
    pub fn shortcut(mut self, binding: impl Into<SharedString>) -> Self {
        self.shortcut = Some(binding.into());
        self
    }

    /// When disabled, it takes no clicks and the keyboard skips it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called on click, or on Enter or Space, in the toolbar and in its menu.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn render(self, size: ControlSize, focus: Option<FocusHandle>, cx: &App) -> Div {
        let keys = self
            .shortcut
            .map(|binding| kbd::text(&binding, cx.platform_info().os));
        let compact_icon = self.icon.filter(|_| !self.show_label);
        let hint = match &keys {
            Some(keys) => Some(format!("{} ({keys})", self.label).into()),
            None => compact_icon.map(|_| self.label.clone()),
        };
        let tooltip_id = (self.id.clone(), "tooltip");
        let selector = format!("ruxtui-toolbar-{}", self.id);
        let on_click = self.on_click;

        let control = if let Some(pressed) = self.pressed {
            let mut toggle = match compact_icon {
                Some(icon) => Toggle::icon_only(self.id, self.label, icon),
                None => Toggle::new(self.id, self.label),
            }
            .pressed(pressed)
            .size(size)
            .disabled(self.disabled);
            if let Some(icon) = self.icon {
                toggle = toggle.icon(icon);
            }
            if let Some(on_click) = on_click {
                toggle = toggle
                    .on_change(move |_, window, cx| on_click(&ClickEvent::default(), window, cx));
            }
            toggle.focus = focus;
            toggle.keyshortcuts = keys;
            toggle.into_any_element()
        } else {
            let mut button = match compact_icon {
                Some(icon) => Button::icon_only(self.id, self.label, icon),
                None => Button::new(self.id, self.label),
            }
            .variant(ButtonVariant::Ghost)
            .size(size)
            .disabled(self.disabled);
            if let Some(icon) = self.icon {
                button = button.icon(icon);
            }
            if let Some(on_click) = on_click {
                button = button.on_click(move |event, window, cx| on_click(event, window, cx));
            }
            button.focus = focus;
            button.keyshortcuts = keys;
            button.into_any_element()
        };
        div()
            .flex_none()
            .debug_selector(move || selector)
            .child(match hint {
                Some(hint) => Tooltip::new(tooltip_id, hint)
                    .child(control)
                    .into_any_element(),
                None => control,
            })
    }

    fn into_entry(self) -> MenuEntry {
        let mut entry = match self.pressed {
            Some(pressed) => MenuEntry::checkbox(self.label, pressed),
            None => MenuEntry::new(self.label),
        }
        .disabled(self.disabled);
        if let Some(icon) = self.icon {
            entry = entry.icon(icon);
        }
        if let Some(shortcut) = self.shortcut {
            entry = entry.shortcut(shortcut);
        }
        if let Some(on_click) = self.on_click {
            entry = entry.on_click(move |event, window, cx| on_click(event, window, cx));
        }
        entry
    }
}

enum Part {
    Item(ToolbarItem),
    Group(SharedString, Vec<ToolbarItem>),
    Content(AnyElement),
    Separator,
}

impl Part {
    fn items(&self) -> &[ToolbarItem] {
        match self {
            Self::Item(item) => std::slice::from_ref(item),
            Self::Group(_, items) => items,
            Self::Content(_) | Self::Separator => &[],
        }
    }

    /// What its size is remembered by, or `None` for a line, whose size is known.
    fn key(&self, index: usize) -> Option<ElementId> {
        match self {
            Self::Item(item) => Some((item.id.clone(), "item").into()),
            Self::Group(label, _) => Some((ElementId::from(label.clone()), "group").into()),
            Self::Content(_) => Some(index.into()),
            Self::Separator => None,
        }
    }
}

/// Row or column with the main actions of a window.
///
/// It fills the space it is given. The actions that do not fit go to a menu at the end,
/// starting with the last one. A group goes as a whole.
///
/// Tab stops once in the toolbar, at the action that had the focus the last time. The
/// arrows, Home and End move through the actions. Controls inside
/// [`content`](Self::content) keep their own stops.
///
/// [`Styled`] methods adjust the toolbar, for example `.p_1().border_b_1()`.
///
/// ```
/// # use ruxtui::{IconName, Toolbar, ToolbarItem};
/// Toolbar::new("editor", "Editor")
///     .item(ToolbarItem::new("undo", "Undo").icon(IconName::Undo))
///     .separator()
///     .group(
///         "Text style",
///         [
///             ToolbarItem::toggle("bold", "Bold", true).icon(IconName::LetterB),
///             ToolbarItem::toggle("italic", "Italic", false).icon(IconName::Italic),
///         ],
///     )
///     .end()
///     .item(ToolbarItem::new("share", "Share"));
/// ```
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    label: SharedString,
    more_label: SharedString,
    axis: Axis,
    size: ControlSize,
    parts: Vec<Part>,
    /// Index of the first part at the far end.
    end: Option<usize>,
    style: StyleRefinement,
}

impl Toolbar {
    /// Creates an empty row. Screen readers announce `label`. The `id` must be unique in
    /// the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            more_label: "More".into(),
            axis: Axis::Horizontal,
            size: ControlSize::Sm,
            parts: Vec::new(),
            end: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an action.
    pub fn item(mut self, item: ToolbarItem) -> Self {
        self.parts.push(Part::Item(item));
        self
    }

    /// Adds related actions, closer together. Screen readers announce `label`, which is
    /// also the heading of the group in the menu. It must be unique in the toolbar.
    pub fn group(
        mut self,
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = ToolbarItem>,
    ) -> Self {
        let items: Vec<_> = items.into_iter().collect();
        if !items.is_empty() {
            self.parts.push(Part::Group(label.into(), items));
        }
        self
    }

    /// Adds a line. It only shows between two things that are visible.
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Separator);
        self
    }

    /// Adds any element, such as a search field, at its own size. It never goes to the
    /// menu.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.parts.push(Part::Content(content.into_any_element()));
        self
    }

    /// Puts what is added after this at the far end. Those actions are the last ones to
    /// go to the menu.
    pub fn end(mut self) -> Self {
        self.end = Some(self.parts.len());
        self
    }

    /// Lays it out as a column, for the side of a window.
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }

    /// Sets the size of every action. The default is small.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Name of the button that opens the menu, and of the menu. The default is "More".
    pub fn more_label(mut self, label: impl Into<SharedString>) -> Self {
        self.more_label = label.into();
        self
    }

    fn is_at_end(&self, index: usize) -> bool {
        self.end.is_some_and(|end| index >= end)
    }

    /// Which parts are visible. GPUI only knows the sizes after the layout, so these are
    /// the ones of the last frame.
    fn fitting_parts(&self, sizes: &Sizes, window: &Window) -> Vec<bool> {
        let rem = window.rem_size();
        let button = self.size.height().to_pixels(rem);
        let extents: Vec<_> = self
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| Extent {
                length: match part.key(index) {
                    // A hidden part keeps the size it had. If it grew, showing it corrects
                    // that.
                    Some(key) => sizes.parts.get(&key).map_or(button, |size| rem * *size),
                    None => px(SEPARATOR_WIDTH),
                },
                kind: match part {
                    Part::Item(_) | Part::Group(..) => Kind::Action,
                    Part::Content(_) => Kind::Content,
                    Part::Separator => Kind::Separator,
                },
                at_end: self.is_at_end(index),
            })
            .collect();
        let room = sizes.room.unwrap_or(Pixels::MAX);
        fit(&extents, room, space::XS.to_pixels(rem), button)
    }
}

impl Styled for Toolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Action,
    Content,
    Separator,
}

struct Extent {
    length: Pixels,
    kind: Kind,
    at_end: bool,
}

/// Hides actions, from the last one and leaving the far end for later, until the rest
/// fits in `room` with the button of the menu.
fn fit(parts: &[Extent], room: Pixels, gap: Pixels, menu_button: Pixels) -> Vec<bool> {
    let has_end = parts.iter().any(|part| part.at_end);
    let mut to_hide: Vec<_> = (0..parts.len())
        .filter(|index| parts[*index].kind == Kind::Action)
        .collect();
    // The next one to hide is the last of the list.
    to_hide.sort_by_key(|index| (!parts[*index].at_end, *index));
    let mut hidden = vec![false; parts.len()];
    let mut overflows = false;
    loop {
        let visible = without_loose_separators(parts, &hidden);
        let lengths = parts
            .iter()
            .zip(&visible)
            .filter(|(_, visible)| **visible)
            .map(|(part, _)| part.length)
            // The space before the far end can shrink to nothing.
            .chain(has_end.then_some(px(0.)))
            .chain(overflows.then_some(menu_button));
        let (count, total) = lengths.fold((0, px(0.)), |(count, total), length| {
            (count + 1, total + length)
        });
        let gaps = gap * (count as f32 - 1.).max(0.);
        if total + gaps <= room + px(ROUNDING) {
            return visible;
        }
        match to_hide.pop() {
            Some(index) => hidden[index] = true,
            None => return visible,
        }
        overflows = true;
    }
}

/// Which parts are visible, with a line only between two others of the same end.
fn without_loose_separators(parts: &[Extent], hidden: &[bool]) -> Vec<bool> {
    let mut visible = vec![false; parts.len()];
    let mut before: Option<&Extent> = None;
    let mut line = None;
    for (index, part) in parts.iter().enumerate() {
        if part.kind == Kind::Separator {
            line = Some(index);
        } else if !hidden[index] {
            if let Some(line) = line.take()
                && before.is_some_and(|before| {
                    before.at_end == part.at_end && parts[line].at_end == part.at_end
                })
            {
                visible[line] = true;
            }
            visible[index] = true;
            before = Some(part);
        }
    }
    visible
}

/// What the last frames measured, along the toolbar.
#[derive(Default)]
struct Sizes {
    room: Option<Pixels>,
    /// In rems, so that a hidden part follows the text size of the window.
    parts: HashMap<ElementId, f32>,
}

#[derive(Default)]
struct State {
    sizes: Sizes,
    /// Action that Tab goes back to.
    last_focused: Option<ElementId>,
}

/// Builds the menu with the parts that did not fit.
#[derive(Default)]
struct Overflow {
    menu: MenuList,
    is_empty: bool,
    /// Whether what comes next is apart from what came before.
    apart: bool,
}

impl Overflow {
    fn add(&mut self, part: Part) {
        let mut menu = std::mem::take(&mut self.menu);
        let is_group = matches!(part, Part::Group(..));
        if (self.apart || is_group) && !self.is_empty {
            menu = menu.separator();
        }
        if let Part::Group(label, _) = &part {
            menu = menu.group(label.clone());
        }
        let items = match part {
            Part::Item(item) => vec![item],
            Part::Group(_, items) => items,
            Part::Content(_) | Part::Separator => Vec::new(),
        };
        self.menu = menu.items(items.into_iter().map(ToolbarItem::into_entry));
        self.is_empty = false;
        self.apart = is_group;
    }
}

/// Where the arrows can go, and what to do when the focused action is not there anymore.
struct Stops {
    toolbar: ElementId,
    ids: Vec<ElementId>,
    handles: Vec<FocusHandle>,
}

impl Stops {
    fn id(toolbar: &ElementId, item: &ElementId) -> ElementId {
        (ElementId::from((toolbar.clone(), "item")), item.to_string()).into()
    }

    fn new(
        toolbar: &Toolbar,
        visible: &[bool],
        state: &Entity<State>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let menu_button: ElementId = (toolbar.id.clone(), "more").into();
        let mut ids = Vec::new();
        // The stop that takes the place of the focused action, if it cannot keep the focus.
        let mut heir = None;
        let mut overflows = false;
        for (part, visible) in toolbar.parts.iter().zip(visible) {
            for item in part.items() {
                overflows |= !visible;
                let id = Self::id(&toolbar.id, &item.id);
                if *visible && !item.disabled {
                    ids.push(id);
                } else if focus::handle(&id, window, cx).is_focused(window) {
                    heir = Some(if *visible { ids.len() } else { usize::MAX });
                }
            }
        }
        if overflows {
            ids.push(menu_button);
        } else if focus::handle(&menu_button, window, cx).is_focused(window) {
            heir = Some(usize::MAX);
        }

        let last_focused = state.read(cx).last_focused.clone();
        let preferred = ids.iter().position(|id| Some(id) == last_focused.as_ref());
        let handles = focus::roving(ids.iter().cloned(), preferred.unwrap_or(0), window, cx);
        if let Some(index) = handles.iter().position(|handle| handle.is_focused(window)) {
            state.update(cx, |state, _| state.last_focused = Some(ids[index].clone()));
        }
        if let Some(heir) = heir
            && let Some(handle) = handles.get(heir).or(handles.last()).cloned()
        {
            // It can only take the focus once it is in the tree.
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }
        Self {
            toolbar: toolbar.id.clone(),
            ids,
            handles,
        }
    }

    fn handle(&self, item: &ToolbarItem) -> Option<FocusHandle> {
        let id = Self::id(&self.toolbar, &item.id);
        let index = self.ids.iter().position(|other| *other == id)?;
        Some(self.handles[index].clone())
    }
}

/// Keeps the sizes for the next frame, and asks for it when they changed. The first child
/// is as large as the room, and the others are the parts named in `keys`.
fn remember_sizes(
    children: &[Bounds<Pixels>],
    keys: &[Option<ElementId>],
    axis: Axis,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) {
    let rem = window.rem_size();
    let mut lengths = children.iter().map(|bounds| bounds.size.along(axis));
    let room = lengths.next();
    let changed = state.update(cx, |state, _| {
        let sizes = &mut state.sizes;
        let mut changed = sizes.room != room;
        sizes.room = room;
        for (key, length) in keys.iter().zip(lengths) {
            if let Some(key) = key {
                let length = length / rem;
                changed |= sizes.parts.insert(key.clone(), length) != Some(length);
            }
        }
        changed
    });
    if changed {
        window.defer(cx, |window, _| window.refresh());
    }
}

fn line(axis: Axis) -> Separator {
    match axis {
        Axis::Horizontal => Separator::vertical().my(space::XS),
        Axis::Vertical => Separator::horizontal()
            .w_auto()
            .self_stretch()
            .mx(space::XS),
    }
}

fn directed(axis: Axis) -> Div {
    let row = div().flex().items_center();
    match axis {
        Axis::Horizontal => row,
        Axis::Vertical => row.flex_col(),
    }
}

impl RenderOnce for Toolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id.clone(), "toolbar"), cx, |_, _| State::default());
        let visible = self.fitting_parts(&state.read(cx).sizes, window);
        let is_measured = state.read(cx).sizes.room.is_some();
        let stops = Stops::new(&self, &visible, &state, window, cx);
        let (axis, size, end) = (self.axis, self.size, self.end);

        let mut row = Vec::new();
        let mut keys = Vec::new();
        let mut overflow = Overflow {
            is_empty: true,
            ..Overflow::default()
        };
        for (index, (part, visible)) in self.parts.into_iter().zip(visible).enumerate() {
            if end == Some(index) {
                overflow.apart = true;
                keys.push(None);
                row.push(div().flex_1().into_any_element());
            }
            let is_separator = matches!(part, Part::Separator);
            overflow.apart |= is_separator;
            if !visible {
                if !is_separator {
                    overflow.add(part);
                }
                continue;
            }
            keys.push(part.key(index));
            let mut control = |item: ToolbarItem| {
                let focus = stops.handle(&item);
                item.render(size, focus, cx)
            };
            row.push(match part {
                Part::Item(item) => control(item).into_any_element(),
                Part::Group(label, items) => directed(axis)
                    .id((ElementId::from(label.clone()), "group"))
                    .role(Role::Group)
                    .aria_label(label)
                    .flex_none()
                    .gap(px(GROUP_GAP))
                    .children(items.into_iter().map(&mut control))
                    .into_any_element(),
                Part::Content(content) => div().flex_none().child(content).into_any_element(),
                Part::Separator => line(axis).into_any_element(),
            });
        }
        if !overflow.is_empty {
            let mut button = Button::icon_only("more-button", self.more_label, IconName::Ellipsis)
                .variant(ButtonVariant::Ghost)
                .size(size);
            button.focus = stops.handles.last().cloned();
            let (side, align) = match axis {
                Axis::Horizontal => (Side::Bottom, Align::End),
                Axis::Vertical => (Side::Right, Align::End),
            };
            let menu = DropdownMenu::new((self.id.clone(), "menu"), button)
                .side(side)
                .align(align)
                .menu(overflow.menu);
            row.push(
                div()
                    .flex_none()
                    .debug_selector(|| "ruxtui-toolbar-more".into())
                    .child(menu)
                    .into_any_element(),
            );
        }

        let content = directed(axis)
            .relative()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .gap(space::XS)
            // Until it is measured, what does not fit would cover what is next to it.
            .when(!is_measured, |this| this.overflow_hidden())
            .on_children_prepainted(move |children, window, cx| {
                remember_sizes(&children, &keys, axis, &state, window, cx);
            })
            .child(canvas(|_, _, _| {}, |_, _, _, _| {}).absolute().inset_0())
            .children(row);

        let handles = stops.handles;
        let mut toolbar = div()
            .id(self.id)
            .role(Role::Toolbar)
            .aria_label(self.label)
            .aria_orientation(match axis {
                Axis::Horizontal => Orientation::Horizontal,
                Axis::Vertical => Orientation::Vertical,
            })
            .flex()
            .map(|this| match axis {
                Axis::Horizontal => this.w_full().min_w_0(),
                Axis::Vertical => this.flex_col().h_full().min_h_0(),
            })
            // Before the button of the menu, which opens it with Up and Down.
            .capture_key_down(move |event, window, cx| {
                let moves = match event.keystroke.key.as_str() {
                    "left" | "right" => axis == Axis::Horizontal,
                    "up" | "down" => axis == Axis::Vertical,
                    _ => true,
                };
                if moves {
                    focus::rove(&handles, event, window, cx);
                }
            })
            .child(content);
        toolbar.style().refine(&self.style);
        toolbar
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{
        Input, Theme,
        components::testing::{click, draw, press, size_of},
    };

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn part(kind: Kind, length: f32, at_end: bool) -> Extent {
        Extent {
            length: px(length),
            kind,
            at_end,
        }
    }

    /// Visible parts of `[10 | 10 | 10] ... [10]`, with a gap of 2 and a menu of 10.
    fn visible_in(room: f32) -> String {
        let parts = [
            part(Kind::Action, 10., false),
            part(Kind::Separator, 1., false),
            part(Kind::Action, 10., false),
            part(Kind::Separator, 1., false),
            part(Kind::Content, 10., false),
            part(Kind::Separator, 1., false),
            part(Kind::Action, 10., true),
        ];
        fit(&parts, px(room), px(2.), px(10.))
            .into_iter()
            .map(|visible| if visible { 'x' } else { '.' })
            .collect()
    }

    #[test]
    fn hides_from_the_last_and_leaves_the_far_end_for_later() {
        assert_eq!(visible_in(54.), "xxxxx.x");
        assert_eq!(visible_in(53.6), "xxxxx.x", "rounding does not count");
        assert_eq!(visible_in(53.), "x..xx.x");
        assert_eq!(visible_in(50.), "....x.x");
        assert_eq!(visible_in(35.), "....x..");
        assert_eq!(visible_in(0.), "....x..", "content always stays");
    }

    fn item(id: &'static str, log: &Log) -> ToolbarItem {
        ToolbarItem::new(id, id)
            .icon(IconName::Undo)
            .on_click(recorder(id, log))
    }

    fn recorder(
        id: &'static str,
        log: &Log,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let log = log.clone();
        move |_, _, _| log.borrow_mut().push(id)
    }

    fn is_shown(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        cx.run_until_parked();
        cx.debug_bounds(selector).is_some()
    }

    /// Four actions of 28px, of which the third one can be disabled, in a row of `room`.
    struct Actions {
        room: Rc<Cell<f32>>,
        disabled: Rc<Cell<bool>>,
        log: Log,
    }

    impl Actions {
        fn draw(cx: &mut TestAppContext, axis: Axis) -> (Self, &mut VisualTestContext) {
            let actions = Self {
                room: Rc::new(Cell::new(400.)),
                disabled: Rc::default(),
                log: Log::default(),
            };
            let (room, disabled) = (actions.room.clone(), actions.disabled.clone());
            let log = actions.log.clone();
            let cx = draw(cx, move || {
                let toolbar = Toolbar::new("bar", "Bar")
                    .item(item("a", &log))
                    .item(item("b", &log))
                    .item(item("c", &log).disabled(disabled.get()))
                    .item(item("d", &log));
                let after = Button::new("after", "After").on_click(recorder("after", &log));
                let room = px(room.get());
                let place = match axis {
                    Axis::Horizontal => div().w(room).child(toolbar),
                    Axis::Vertical => div().h(room).child(toolbar.vertical()),
                };
                div().child(place).child(after)
            });
            (actions, cx)
        }

        fn resize(&self, room: f32, cx: &mut VisualTestContext) {
            self.room.set(room);
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn what_does_not_fit_goes_to_the_menu_and_comes_back(cx: &mut TestAppContext) {
        let (actions, cx) = Actions::draw(cx, Axis::Horizontal);
        assert_eq!(size_of(cx, "ruxtui-toolbar-a"), (28., 28.));
        assert!(!is_shown(cx, "ruxtui-toolbar-more"));

        // Three buttons and two gaps.
        actions.resize(92., cx);
        assert!(is_shown(cx, "ruxtui-toolbar-b"));
        assert!(!is_shown(cx, "ruxtui-toolbar-c"));
        click(cx, "ruxtui-toolbar-more");
        assert!(is_shown(cx, "ruxtui-menu-0-1"));
        assert!(!is_shown(cx, "ruxtui-menu-0-2"));
        click(cx, "ruxtui-menu-0-1");
        assert_eq!(actions.log.take(), ["d"]);

        // Four buttons and three gaps.
        actions.resize(124., cx);
        assert!(is_shown(cx, "ruxtui-toolbar-d"));
        assert!(!is_shown(cx, "ruxtui-toolbar-more"));
    }

    #[gpui::test]
    fn is_one_stop_that_the_arrows_move_in(cx: &mut TestAppContext) {
        let (actions, cx) = Actions::draw(cx, Axis::Horizontal);
        actions.disabled.set(true);
        actions.resize(400., cx);
        press(
            cx,
            "tab enter right enter right enter right enter end enter",
        );
        assert_eq!(actions.log.take(), ["a", "b", "d", "a", "d"]);
        press(cx, "home up down ctrl-right enter left enter left space");
        assert_eq!(actions.log.take(), ["a", "d", "b"]);
        press(cx, "tab enter shift-tab enter");
        assert_eq!(actions.log.take(), ["after", "b"], "back where it was");
    }

    #[gpui::test]
    fn the_menu_is_the_last_stop(cx: &mut TestAppContext) {
        let (actions, cx) = Actions::draw(cx, Axis::Horizontal);
        actions.resize(92., cx);
        press(cx, "tab end down");
        assert!(is_shown(cx, "ruxtui-menu-0"));
        press(cx, "down enter");
        assert_eq!(actions.log.take(), ["d"]);
        assert!(!is_shown(cx, "ruxtui-menu-0"));
        press(cx, "left enter");
        assert_eq!(
            actions.log.take(),
            ["b"],
            "the focus was on the menu button"
        );
    }

    #[gpui::test]
    fn a_column_uses_up_and_down(cx: &mut TestAppContext) {
        let (actions, cx) = Actions::draw(cx, Axis::Vertical);
        assert!(is_shown(cx, "ruxtui-toolbar-d"));
        actions.resize(92., cx);
        assert!(!is_shown(cx, "ruxtui-toolbar-c"));
        let button = cx.debug_bounds("ruxtui-toolbar-more").unwrap();
        press(cx, "tab down right enter down up down");
        assert_eq!(actions.log.take(), ["b"]);
        assert!(!is_shown(cx, "ruxtui-menu-0"), "the arrows only move");
        press(cx, "down enter up enter");
        assert_eq!(actions.log.take(), ["a"], "around to the first one");
        let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
        assert!(menu.left() >= button.right());
    }

    #[gpui::test]
    fn keeps_the_focus_when_the_focused_action_goes_away(cx: &mut TestAppContext) {
        let (actions, cx) = Actions::draw(cx, Axis::Horizontal);
        press(cx, "tab right right");
        actions.disabled.set(true);
        actions.resize(400., cx);
        press(cx, "enter");
        assert_eq!(actions.log.take(), ["d"], "to the next one when disabled");

        actions.resize(92., cx);
        press(cx, "enter");
        assert!(is_shown(cx, "ruxtui-menu-0"), "to the menu with it");
        press(cx, "escape");
        actions.resize(400., cx);
        press(cx, "enter");
        assert_eq!(actions.log.take(), ["d"], "to the last one without a menu");
    }

    #[gpui::test]
    fn a_group_goes_as_a_whole_and_the_far_end_stays(cx: &mut TestAppContext) {
        let room = Rc::new(Cell::new(300.));
        let width = room.clone();
        let log = Log::default();
        let result = log.clone();
        let cx = draw(cx, move || {
            let toggle = |id, pressed| {
                ToolbarItem::toggle(id, id, pressed)
                    .icon(IconName::LetterB)
                    .on_click(recorder(id, &log))
            };
            let toolbar = Toolbar::new("bar", "Bar")
                .item(item("undo", &log).shortcut("secondary-z"))
                .separator()
                .group("Empty", [])
                .group("Style", [toggle("bold", true), toggle("italic", false)])
                .item(item("print", &log))
                .separator()
                .content(div().w(px(50.)).h(px(20.)))
                .end()
                .item(item("share", &log));
            div().w(px(width.get())).child(toolbar)
        });
        let right = |cx: &mut VisualTestContext, selector| {
            f32::from(cx.debug_bounds(selector).expect("painted").right())
        };
        assert_eq!(right(cx, "ruxtui-toolbar-share"), 300.);
        let bold = cx.debug_bounds("ruxtui-toolbar-bold").unwrap();
        let italic = cx.debug_bounds("ruxtui-toolbar-italic").unwrap();
        assert_eq!(italic.left() - bold.right(), px(2.));
        click(cx, "ruxtui-toolbar-italic");
        assert_eq!(result.take(), ["italic"]);

        room.set(200.);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(is_shown(cx, "ruxtui-toolbar-undo"));
        assert!(!is_shown(cx, "ruxtui-toolbar-bold"));
        assert!(!is_shown(cx, "ruxtui-toolbar-italic"));
        assert_eq!(right(cx, "ruxtui-toolbar-more"), 200.);
        // Heading, bold, italic, line, print.
        click(cx, "ruxtui-toolbar-more");
        click(cx, "ruxtui-menu-0-1");
        click(cx, "ruxtui-toolbar-more");
        click(cx, "ruxtui-menu-0-4");
        assert_eq!(result.take(), ["bold", "print"]);

        room.set(90.);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(!is_shown(cx, "ruxtui-toolbar-share"));
        // Undo, line, heading, bold, italic, line, print, line, share.
        click(cx, "ruxtui-toolbar-more");
        click(cx, "ruxtui-menu-0-8");
        assert_eq!(result.take(), ["share"]);
    }

    #[gpui::test]
    fn labels_show_without_an_icon_or_when_asked(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(400.)).child(
                Toolbar::new("bar", "Bar")
                    .size(ControlSize::Md)
                    .item(ToolbarItem::new("text", "Text"))
                    .item(
                        ToolbarItem::new("both", "Text")
                            .icon(IconName::Undo)
                            .show_label(),
                    )
                    .item(ToolbarItem::toggle("toggle", "Text", false))
                    .item(ToolbarItem::toggle("icon", "Text", false).icon(IconName::LetterB)),
            )
        });
        let (text, height) = size_of(cx, "ruxtui-toolbar-text");
        assert_eq!(height, 32.);
        assert!(text > 40.);
        // The icon and its gap.
        assert_eq!(size_of(cx, "ruxtui-toolbar-both").0, text + 22.);
        assert_eq!(size_of(cx, "ruxtui-toolbar-toggle").0, text);
        assert_eq!(size_of(cx, "ruxtui-toolbar-icon"), (32., 32.));
    }

    #[gpui::test]
    fn the_tooltip_has_what_the_button_does_not_show(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(400.)).child(
                Toolbar::new("bar", "Bar")
                    .item(ToolbarItem::new("icon", "Undo").icon(IconName::Undo))
                    .item(ToolbarItem::new("text", "Save"))
                    .item(ToolbarItem::new("keys", "Save").shortcut("f2")),
            )
        });
        for (selector, expected) in [
            ("ruxtui-toolbar-icon", true),
            ("ruxtui-toolbar-text", false),
            ("ruxtui-toolbar-keys", true),
        ] {
            let position = cx.debug_bounds(selector).unwrap().center();
            cx.simulate_mouse_move(position, None, Modifiers::default());
            assert_eq!(is_shown(cx, "ruxtui-tooltip"), expected, "{selector}");
        }
    }

    #[gpui::test]
    fn a_field_keeps_its_own_stop_and_arrows(cx: &mut TestAppContext) {
        let log = Log::default();
        let result = log.clone();
        let input: Rc<RefCell<Option<Entity<Input>>>> = Rc::default();
        let slot = input.clone();
        let cx = draw(cx, move || {
            let field = slot.borrow().clone();
            let mut toolbar = Toolbar::new("bar", "Bar")
                .item(item("a", &log))
                .item(item("b", &log));
            if let Some(field) = field {
                toolbar = toolbar.content(div().w(px(100.)).child(field));
            }
            div().w(px(400.)).child(toolbar)
        });
        let field = cx.update(|window, cx| {
            window.refresh();
            cx.new(|cx| Input::new("Search", cx))
        });
        *input.borrow_mut() = Some(field.clone());
        cx.run_until_parked();
        press(cx, "tab tab");
        cx.simulate_input("xz");
        press(cx, "left");
        cx.simulate_input("y");
        assert_eq!(
            field.read_with(cx, |field, _| field.value().to_string()),
            "xyz"
        );
        press(cx, "shift-tab enter");
        assert_eq!(result.take(), ["a"]);
    }

    #[gpui::test]
    fn a_label_that_grows_makes_room_for_itself(cx: &mut TestAppContext) {
        let label = Rc::new(Cell::new("1"));
        let text = label.clone();
        let cx = draw(cx, move || {
            div().w(px(100.)).child(
                Toolbar::new("bar", "Bar")
                    .item(ToolbarItem::new("zoom", text.get()))
                    .item(ToolbarItem::new("print", "Print").icon(IconName::Printer)),
            )
        });
        assert!(is_shown(cx, "ruxtui-toolbar-print"));
        label.set("One hundred");
        cx.update(|window, _| window.refresh());
        assert!(!is_shown(cx, "ruxtui-toolbar-print"));
    }

    #[gpui::test]
    fn has_roles_and_names_in_both_themes(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(100.)).child(
                Toolbar::new("bar", "Editor")
                    .p_1()
                    .more_label("Other actions")
                    .group(
                        "Style",
                        [ToolbarItem::toggle("bold", "Bold", true)
                            .icon(IconName::LetterB)
                            .shortcut("f3")],
                    )
                    .separator()
                    .item(ToolbarItem::new("undo", "Undo").shortcut("f2"))
                    .item(ToolbarItem::new("long", "Something long")),
            )
        });
        cx.simulate_accessibility_activation();
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            cx.run_until_parked();
            let tree = cx
                .update(|window, _| window.debug_a11y_tree_json())
                .unwrap();
            for expected in [
                r#""role": "Toolbar""#,
                r#""label": "Editor""#,
                r#""role": "Group""#,
                r#""label": "Style""#,
                r#""label": "Bold""#,
                r#""label": "Other actions""#,
                "F3",
            ] {
                assert!(tree.contains(expected), "{expected} in {tree}");
            }
        }
    }
}
