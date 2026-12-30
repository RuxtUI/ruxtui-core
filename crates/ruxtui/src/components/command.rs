use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ClickEvent, CursorStyle, Div, ElementId, Empty, Entity, Focusable,
    IntoElement, KeyBinding, ParentElement, Pixels, Rems, RenderOnce, Role, ScrollHandle,
    SharedString, Stateful, StyleRefinement, Styled, Window, actions, canvas, div, point,
    prelude::*, px, rems,
};

use super::{
    Icon, IconName, Input, LiveRegion, Separator, dialog, focus, input, kbd,
    modal::{self, Modal},
    scroll_area,
    search::Query,
    text_editor, window_frame,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Goes with the context of the field, whose keys the palette takes over.
pub(super) const KEY_CONTEXT: &str = "RuxtuiCommand";
const LIST_HEIGHT: Rems = rems(18.);
const ROW_PADDING: Rems = rems(0.375);
/// Space kept between the highlighted item and the edges of the list.
const SCROLL_MARGIN: f32 = 4.;
const DIALOG_WIDTH: f32 = 384.;
const WINDOW_MARGIN: f32 = 16.;

actions!(
    ruxtui_command,
    [
        HighlightPrevious,
        HighlightNext,
        HighlightFirst,
        HighlightLast,
        Choose
    ]
);

/// Call it after binding the keys of [`Input`]: the last binding wins, and the field
/// has its own Home, End and Enter.
pub(super) fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", HighlightPrevious, context),
        KeyBinding::new("down", HighlightNext, context),
        KeyBinding::new("home", HighlightFirst, context),
        KeyBinding::new("end", HighlightLast, context),
        KeyBinding::new("enter", Choose, context),
    ]);
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type LeaveHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// One action of a [`CommandPalette`].
///
/// ```
/// # use ruxtui::{CommandItem, IconName};
/// CommandItem::new("Billing")
///     .icon(IconName::CreditCard)
///     .shortcut("secondary-b")
///     .keywords(["invoice", "payment"])
///     .on_click(|_, _window, _cx| println!("billing"));
/// ```
pub struct CommandItem {
    label: SharedString,
    icon: Option<IconName>,
    shortcut: Option<SharedString>,
    keywords: Vec<SharedString>,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl CommandItem {
    /// Creates an item. The search looks for its label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            keywords: Vec::new(),
            disabled: false,
            on_click: None,
        }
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

    /// Sets other words that find the item. They are not shown.
    pub fn keywords<T: Into<SharedString>>(
        mut self,
        keywords: impl IntoIterator<Item = T>,
    ) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// When disabled, it takes no clicks and the keyboard skips it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called on click, or on Enter while it is highlighted. In a [`CommandDialog`],
    /// the dialog has already been asked to close, and focus is back where it was.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn matches(&self, query: &Query) -> bool {
        let keywords = self.keywords.iter().map(AsRef::as_ref);
        query.matches([self.label.as_ref()].into_iter().chain(keywords))
    }
}

enum Row {
    Item(CommandItem),
    Group(SharedString),
    Separator,
}

/// Search field over a list of actions.
///
/// It keeps the text and the highlighted item by itself. An item matches when its
/// label and keywords contain every word typed, in any order. The first match is
/// highlighted.
///
/// Focus stays in the field: the arrows, Home and End move the highlight and Enter
/// runs the item. To open it over the page, put it in a [`CommandDialog`].
///
/// [`Styled`] methods adjust the box, for example `.max_w(px(384.))`.
///
/// ```
/// # use ruxtui::{CommandItem, CommandPalette, IconName};
/// CommandPalette::new("commands", "Commands")
///     .placeholder("Type a command or search...")
///     .group("Suggestions")
///     .items(["Calendar", "Calculator"].map(CommandItem::new))
///     .separator()
///     .group("Settings")
///     .item(CommandItem::new("Profile").icon(IconName::User).shortcut("secondary-p"));
/// ```
#[derive(IntoElement)]
pub struct CommandPalette {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    empty: SharedString,
    rows: Vec<Row>,
    /// Set inside a dialog, which draws the outline. Runs before the chosen item.
    leave: Option<LeaveHandler>,
    style: StyleRefinement,
}

impl CommandPalette {
    /// Creates an empty palette. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: SharedString::default(),
            empty: "No results found.".into(),
            rows: Vec::new(),
            leave: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the text shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Replaces the message shown when nothing matches, "No results found."
    pub fn empty(mut self, message: impl Into<SharedString>) -> Self {
        self.empty = message.into();
        self
    }

    /// Adds an item.
    pub fn item(mut self, item: CommandItem) -> Self {
        self.rows.push(Row::Item(item));
        self
    }

    /// Adds several items. An `Option` adds one or none.
    pub fn items(mut self, items: impl IntoIterator<Item = CommandItem>) -> Self {
        self.rows.extend(items.into_iter().map(Row::Item));
        self
    }

    /// Starts a group with a heading. It goes on until the next group or separator,
    /// and is hidden while none of its items match.
    pub fn group(mut self, label: impl Into<SharedString>) -> Self {
        self.rows.push(Row::Group(label.into()));
        self
    }

    /// Adds a line between items. It is hidden during a search.
    pub fn separator(mut self) -> Self {
        self.rows.push(Row::Separator);
        self
    }
}

impl Styled for CommandPalette {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct State {
    input: Entity<Input>,
    /// Text for which `active` was chosen.
    query: SharedString,
    /// Row of the highlighted item.
    active: Option<usize>,
    scroll: ScrollHandle,
    /// Vertical offset on screen. The one in `scroll` is ahead of it after an event.
    painted: Pixels,
    /// Whether the highlighted item still has to be scrolled into view.
    reveal: bool,
}

impl State {
    /// Vertical offset within the limits, which GPUI only applies on the next frame.
    fn offset(&self) -> Pixels {
        let limit = self.scroll.max_offset().y;
        self.scroll.offset().y.clamp(-limit, px(0.))
    }
}

#[derive(Clone, Copy)]
enum Step {
    Previous,
    Next,
    First,
    Last,
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    state: Entity<State>,
    rows: Rc<[Row]>,
    leave: Option<LeaveHandler>,
}

impl Behavior {
    fn item(&self, row: usize) -> Option<&CommandItem> {
        match self.rows.get(row) {
            Some(Row::Item(item)) => Some(item),
            _ => None,
        }
    }

    /// Rows of the items that match the text.
    fn matches(&self, cx: &App) -> Vec<usize> {
        let query = Query::new(self.state.read(cx).input.read(cx).value());
        (0..self.rows.len())
            .filter(|row| self.item(*row).is_some_and(|item| item.matches(&query)))
            .collect()
    }

    /// Matches that can be highlighted. Goes to the first one if the text changed or the
    /// highlighted item is gone. The key handlers call it too, because a key can arrive
    /// before the frame that shows the last letter.
    fn sync(&self, cx: &mut App) -> Vec<usize> {
        let mut rows = self.matches(cx);
        rows.retain(|row| self.item(*row).is_some_and(|item| !item.disabled));
        let query = self.state.read(cx).input.read(cx).value().clone();
        self.state.update(cx, |state, _| {
            let is_gone = !state.active.is_some_and(|active| rows.contains(&active));
            if is_gone || state.query != query {
                state.query = query;
                state.active = rows.first().copied();
                state.reveal = true;
            }
        });
        rows
    }

    fn step(&self, step: Step, cx: &mut App) {
        let rows = self.sync(cx);
        let active = self.state.read(cx).active;
        let Some(current) = rows.iter().position(|row| Some(*row) == active) else {
            return;
        };
        let last = rows.len() - 1;
        let next = match step {
            Step::Previous => current.checked_sub(1).unwrap_or(last),
            Step::Next if current == last => 0,
            Step::Next => current + 1,
            Step::First => 0,
            Step::Last => last,
        };
        self.state.update(cx, |state, cx| {
            state.active = Some(rows[next]);
            state.reveal = true;
            cx.notify();
        });
    }

    fn choose_active(&self, window: &mut Window, cx: &mut App) {
        self.sync(cx);
        if let Some(active) = self.state.read(cx).active {
            self.choose(active, &ClickEvent::default(), window, cx);
        }
    }

    fn choose(&self, row: usize, event: &ClickEvent, window: &mut Window, cx: &mut App) {
        if let Some(leave) = &self.leave {
            leave(window, cx);
        }
        if let Some(on_click) = self.item(row).and_then(|item| item.on_click.as_ref()) {
            on_click(event, window, cx);
        }
    }

    /// Does not scroll: the list would move under the pointer.
    fn on_pointer(&self, row: usize, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            if state.active != Some(row) {
                state.active = Some(row);
                cx.notify();
            }
        });
    }

    /// Keeps the wheel from also scrolling the page, until the list gets to the end.
    fn after_wheel(&self, cx: &mut App) {
        let state = self.state.read(cx);
        if state.offset() != state.painted {
            cx.stop_propagation();
        }
    }

    fn list(
        &self,
        matches: &[usize],
        label: SharedString,
        item_radius: Pixels,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let searching = !Query::new(&state.query).is_empty();
        let count = matches.len();
        let mut positions = matches.iter().copied().zip(1..).peekable();
        let mut parts: Vec<AnyElement> = Vec::new();
        let mut heading = None;
        let mut items: Vec<AnyElement> = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            match row {
                Row::Item(item) => {
                    if let Some((_, position)) = positions.next_if(|(row, _)| *row == index) {
                        items.push(
                            self.row(index, item, item_radius, position == 1, cx)
                                .aria_position_in_set(position)
                                .aria_size_of_set(count)
                                .into_any_element(),
                        );
                    }
                }
                Row::Group(label) => {
                    parts.extend(section(heading.take(), std::mem::take(&mut items), cx));
                    heading = Some((index, label.clone()));
                }
                Row::Separator => {
                    parts.extend(section(heading.take(), std::mem::take(&mut items), cx));
                    if !searching {
                        parts.push(Separator::horizontal().into_any_element());
                    }
                }
            }
        }
        parts.extend(section(heading, items, cx));

        div()
            .id("list")
            .role(Role::ListBox)
            .aria_label(label)
            .debug_selector(|| "ruxtui-command-list".into())
            .flex()
            .flex_col()
            .min_h_0()
            .max_h(LIST_HEIGHT)
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&state.scroll)
            .children(parts)
    }

    fn row(
        &self,
        index: usize,
        item: &CommandItem,
        radius: Pixels,
        is_first: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let state = self.state.read(cx);
        let is_active = state.active == Some(index);
        let colors = &cx.theme().colors;
        let shortcut = item
            .shortcut
            .as_ref()
            .map(|binding| kbd::text(binding, cx.platform_info().os));
        let (pointer, click) = (self.clone(), self.clone());

        div()
            .id(index)
            .role(Role::ListBoxOption)
            .aria_label(item.label.clone())
            .aria_selected(is_active)
            .when_some(shortcut.clone(), |this, keys| this.aria_keyshortcuts(keys))
            .when(is_active, |this| this.aria_active_descendant())
            .debug_selector(move || format!("ruxtui-command-{index}"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::SM)
            .px(space::SM)
            .py(ROW_PADDING)
            .rounded(radius)
            .when(is_active, |this| this.bg(colors.muted))
            .map(|this| {
                if item.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::Arrow);
                }
                this.cursor_pointer()
                    .on_mouse_move(move |_, _, cx| pointer.on_pointer(index, cx))
                    .on_click(move |event, window, cx| {
                        // A tap does not move the pointer first.
                        click.on_pointer(index, cx);
                        click.choose(index, event, window, cx);
                    })
            })
            .children(item.icon.map(Icon::new))
            .child(
                div()
                    .flex_auto()
                    .min_w_0()
                    .truncate()
                    .child(item.label.clone()),
            )
            .when_some(shortcut, |this, keys| {
                this.child(
                    div()
                        .flex_none()
                        .text_token(text::XS)
                        // The muted color misses AA on the fill of the highlight.
                        .when(!is_active, |this| this.text_color(colors.muted_foreground))
                        .child(keys),
                )
            })
            .when(is_active && state.reveal, |this| {
                this.child(self.revealer(is_first))
            })
    }

    /// Scrolls the list just enough to show the item it is in. The first item also shows
    /// the heading above it.
    fn revealer(&self, is_first: bool) -> impl IntoElement + use<> {
        let state = self.state.clone();
        canvas(
            move |bounds, window, cx| {
                let scroll = state.update(cx, |state, _| {
                    state.reveal = false;
                    state.scroll.clone()
                });
                let current = scroll.offset();
                let shift = if is_first {
                    -current.y
                } else {
                    let target = bounds.dilate(px(SCROLL_MARGIN));
                    scroll_area::shift_into_view(target, scroll.bounds(), Axis::Vertical)
                };
                if shift != px(0.) {
                    scroll.set_offset(current + point(px(0.), shift));
                    // This frame has already placed the items.
                    window.defer(cx, |window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

/// Items under their heading, or nothing without items.
pub(super) fn section(
    heading: Option<(usize, SharedString)>,
    items: Vec<AnyElement>,
    cx: &App,
) -> Option<AnyElement> {
    if items.is_empty() {
        return None;
    }
    let section = div().flex().flex_col().flex_none().p(space::XS);
    let Some((index, label)) = heading else {
        return Some(section.children(items).into_any_element());
    };
    let title = div()
        .px(space::SM)
        .py(ROW_PADDING)
        .text_token(text::XS)
        .font_weight(weight::MEDIUM)
        .text_color(cx.theme().colors.muted_foreground)
        .child(label.clone());
    Some(
        section
            .id(("group", index))
            .role(Role::Group)
            .aria_label(label)
            .child(title)
            .children(items)
            .into_any_element(),
    )
}

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label.clone();
        let state = window.use_keyed_state((self.id.clone(), "command"), cx, |_, cx| State {
            input: cx.new(|cx| Input::new(label, cx)),
            query: SharedString::default(),
            active: None,
            scroll: ScrollHandle::new(),
            painted: px(0.),
            reveal: false,
        });
        let input = state.read(cx).input.clone();
        input.update(cx, |input, _| {
            input.placeholder = self.placeholder.clone();
            input.grouped = Some((ROW_PADDING, ControlSize::PADDING));
            input.focused_by_parent = true;
        });
        let in_dialog = self.leave.is_some();
        let behavior = Behavior {
            state: state.clone(),
            rows: self.rows.into(),
            leave: self.leave,
        };
        behavior.sync(cx);
        state.update(cx, |state, _| state.painted = state.offset());

        let matches = behavior.matches(cx);
        let is_empty = matches.is_empty();
        let focus = input.focus_handle(cx);
        // The palette has the focus and passes the keys on to the field: screen readers only
        // follow the highlighted item inside the element that has the focus.
        let root = focus::track(div().id(self.id), &focus, cx);
        let root = input.update(cx, |_, cx| text_editor::with_keys(root, cx));

        let theme = cx.theme();
        let colors = &theme.colors;
        let item_radius = if in_dialog {
            theme.radius
        } else {
            theme.radius * 0.6
        };
        let list = behavior.list(&matches, self.label.clone(), item_radius, cx);
        let message = if is_empty {
            self.empty
        } else {
            SharedString::default()
        };
        let status = LiveRegion::around(
            "empty",
            message.clone(),
            div().when(is_empty, |this| {
                this.debug_selector(|| "ruxtui-command-empty".into())
                    .flex_none()
                    .py(space::XL)
                    .px(space::SM)
                    .text_center()
                    .child(message)
            }),
        );

        let field = div()
            .flex()
            .flex_none()
            .items_center()
            .h(ControlSize::Md.height())
            .m(space::XS)
            .mb(px(0.))
            .pl(space::SM)
            .rounded(theme.radius)
            .border_1()
            .border_color(colors.input.opacity(0.3))
            .bg(colors.input.opacity(0.3))
            .child(Icon::new(IconName::Search).color(colors.muted_foreground))
            .child(div().flex_1().min_w_0().h_full().child(input.clone()));

        let step = |step: Step| {
            let behavior = behavior.clone();
            move |cx: &mut App| behavior.step(step, cx)
        };
        let (previous, next) = (step(Step::Previous), step(Step::Next));
        let (first, last) = (step(Step::First), step(Step::Last));
        let wheel = behavior.clone();

        let mut root = root
            .role(Role::EditableComboBox)
            .aria_label(self.label)
            .aria_expanded(!is_empty)
            .aria_value(input.read(cx).value().clone())
            .aria_placeholder(self.placeholder)
            .key_context(format!("{} {KEY_CONTEXT}", input::KEY_CONTEXT).as_str())
            .on_action(move |_: &HighlightPrevious, _, cx| previous(cx))
            .on_action(move |_: &HighlightNext, _, cx| next(cx))
            .on_action(move |_: &HighlightFirst, _, cx| first(cx))
            .on_action(move |_: &HighlightLast, _, cx| last(cx))
            .on_action(move |_: &Choose, window, cx| behavior.choose_active(window, cx))
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .p(space::XS)
            .rounded(theme.radius_xl())
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .text_token(text::BASE)
            .when(!in_dialog, |this| {
                this.border_1().border_color(colors.border)
            });
        root.style().refine(&self.style);
        root.child(field)
            .child(
                div()
                    .id("scroll")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    // Runs after the list has moved, because it is behind it.
                    .on_scroll(move |_, _, cx| wheel.after_wheel(cx))
                    .child(list),
            )
            .child(status)
    }
}

/// [`CommandPalette`] in a window over the page.
///
/// It is controlled, like [`Dialog`](super::Dialog): render it always, set
/// [`open`](Self::open), and close it in [`on_close`](Self::on_close), which runs on
/// Escape, on a click outside and before the action of an item. Closing gives focus
/// back to the control that had it, and the next time the field starts empty.
///
/// The application binds the shortcut that opens it.
///
/// [`Styled`] methods adjust the panel, for example `.max_w(px(560.))`.
///
/// ```
/// # use ruxtui::{CommandDialog, CommandItem, CommandPalette};
/// let palette = CommandPalette::new("commands", "Commands")
///     .items(["Calendar", "Calculator"].map(CommandItem::new));
/// CommandDialog::new(palette)
///     .open(true)
///     .on_close(|_window, _cx| { /* ... */ });
/// ```
#[derive(IntoElement)]
pub struct CommandDialog {
    modal: Modal,
    palette: CommandPalette,
    style: StyleRefinement,
}

impl CommandDialog {
    /// Creates a closed dialog, with the `id` and the label of the palette.
    pub fn new(palette: CommandPalette) -> Self {
        Self {
            modal: Modal::new(palette.id.clone(), palette.label.clone()),
            palette,
            style: StyleRefinement::default(),
        }
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.modal.open = open;
        self
    }

    /// Called when the user asks to close the dialog or chooses an item.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.modal.on_close(handler);
        self
    }
}

impl Styled for CommandDialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CommandDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(shown) = self.modal.follow(window, cx) else {
            return Empty.into_any_element();
        };
        let mut palette = self.palette;
        palette.leave = Some(Rc::new(shown.leave()));

        let theme = cx.theme();
        let height = window_frame::content_bounds(window).size.height;
        // High on the page, so that the field stays put while the list changes.
        let top = height / 3.;
        let mut panel = shown
            .panel("ruxtui-command-dialog", cx)
            .top(px(dialog::RISE * (1. - shown.progress())))
            .w_full()
            .max_w(px(DIALOG_WIDTH))
            .max_h(height - top - px(WINDOW_MARGIN))
            .rounded(theme.radius_xl())
            .border_1()
            .border_color(theme.colors.foreground.opacity(0.1));
        panel.style().refine(&self.style);

        let backdrop = modal::backdrop(window, cx)
            .items_start()
            .justify_center()
            .px(px(WINDOW_MARGIN))
            .pt(top)
            .child(panel.child(palette));
        shown.layer(backdrop, window)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{
        Button, Dialog,
        components::testing::{click, draw, press, size_of, wait},
    };

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn logging(log: &Log, name: &'static str) -> CommandItem {
        let log = log.clone();
        CommandItem::new(name).on_click(move |_, _, _| log.borrow_mut().push(name))
    }

    /// Rows: 1 Calendar, 2 Mail (disabled), 3 Calculator, 4 line, 6 Billing.
    fn palette(log: &Log) -> CommandPalette {
        CommandPalette::new("commands", "Commands")
            .placeholder("Search...")
            .group("Suggestions")
            .item(logging(log, "Calendar").icon(IconName::Calendar))
            .item(logging(log, "Mail").disabled(true))
            .item(logging(log, "Calculator"))
            .separator()
            .group("Settings")
            .item(
                logging(log, "Billing")
                    .shortcut("secondary-b")
                    .keywords(["invoice"]),
            )
    }

    fn show(cx: &mut TestAppContext) -> (Log, &mut VisualTestContext) {
        let log = Log::default();
        let items = log.clone();
        let cx = draw(cx, move || div().w(px(300.)).child(palette(&items)));
        press(cx, "tab");
        (log, cx)
    }

    fn is_shown(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        cx.debug_bounds(selector).is_some()
    }

    #[gpui::test]
    fn enter_runs_the_first_item(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["Calendar"]);
    }

    #[gpui::test]
    fn the_keyboard_moves_around_and_skips_disabled_items(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        for (keys, expected) in [
            ("down enter", "Calculator"),
            ("down enter", "Billing"),
            ("down enter", "Calendar"),
            ("up enter", "Billing"),
            ("home enter", "Calendar"),
            ("end enter", "Billing"),
        ] {
            press(cx, keys);
            assert_eq!(log.borrow().last(), Some(&expected), "{keys}");
        }
    }

    #[gpui::test]
    fn typing_filters_and_goes_back_to_the_first_match(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        press(cx, "end");
        cx.simulate_input("cal");
        assert!(is_shown(cx, "ruxtui-command-1") && is_shown(cx, "ruxtui-command-3"));
        assert!(!is_shown(cx, "ruxtui-command-2") && !is_shown(cx, "ruxtui-command-6"));
        press(cx, "enter");
        cx.simulate_input("cu");
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["Calendar", "Calculator"]);
    }

    #[gpui::test]
    fn keywords_find_an_item(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        cx.simulate_input("INV");
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["Billing"]);
    }

    #[gpui::test]
    fn says_when_nothing_matches(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        assert!(!is_shown(cx, "ruxtui-command-empty"));
        cx.simulate_input("zzz");
        assert!(is_shown(cx, "ruxtui-command-empty"));
        press(cx, "down enter");
        assert!(log.borrow().is_empty());
        press(cx, "backspace backspace backspace enter");
        assert_eq!(*log.borrow(), ["Calendar"]);
    }

    #[gpui::test]
    fn a_disabled_match_is_shown_but_does_not_run(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        cx.simulate_input("mail");
        assert!(is_shown(cx, "ruxtui-command-2"));
        press(cx, "enter");
        click(cx, "ruxtui-command-2");
        assert!(log.borrow().is_empty());
    }

    #[gpui::test]
    fn the_pointer_highlights_and_a_click_keeps_the_focus(cx: &mut TestAppContext) {
        let (log, cx) = show(cx);
        let row = cx.debug_bounds("ruxtui-command-3").unwrap().center();
        cx.simulate_mouse_move(row, None, Modifiers::default());
        press(cx, "enter");
        click(cx, "ruxtui-command-6");
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["Calculator", "Billing", "Billing"]);
    }

    #[gpui::test]
    fn tab_stops_once(cx: &mut TestAppContext) {
        let log = Log::default();
        let items = log.clone();
        let clicks = Rc::new(Cell::new((0, 0)));
        let count = clicks.clone();
        let cx = draw(cx, move || {
            let (before, after) = (count.clone(), count.clone());
            div()
                .w(px(300.))
                .child(Button::new("before", "Before").on_click(move |_, _, _| {
                    before.set((before.get().0 + 1, before.get().1));
                }))
                .child(palette(&items))
                .child(Button::new("after", "After").on_click(move |_, _, _| {
                    after.set((after.get().0, after.get().1 + 1));
                }))
        });
        press(cx, "tab tab enter tab enter");
        assert_eq!((log.borrow().len(), clicks.get()), (1, (0, 1)));
        press(cx, "shift-tab enter shift-tab enter");
        assert_eq!((log.borrow().len(), clicks.get()), (2, (1, 1)));
    }

    #[gpui::test]
    fn matches_the_measures_of_the_reference(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        // 300 minus the border and the padding of the box and of the group.
        assert_eq!(size_of(cx, "ruxtui-command-1"), (282., 32.));
    }

    fn long(cx: &mut TestAppContext) -> &mut VisualTestContext {
        let cx = draw(cx, || {
            CommandPalette::new("long", "Long")
                .w(px(300.))
                .group("Numbers")
                .items((0..30).map(|n| CommandItem::new(format!("Item {n}"))))
        });
        press(cx, "tab");
        cx
    }

    fn is_in_view(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        let list = cx.debug_bounds("ruxtui-command-list").unwrap();
        let row = cx.debug_bounds(selector).unwrap();
        row.top() >= list.top() && row.bottom() <= list.bottom()
    }

    #[gpui::test]
    fn the_highlighted_item_scrolls_into_view(cx: &mut TestAppContext) {
        let cx = long(cx);
        assert_eq!(size_of(cx, "ruxtui-command-list").1, 288.);
        let start = cx.debug_bounds("ruxtui-command-1").unwrap();
        assert!(!is_in_view(cx, "ruxtui-command-30"));
        press(cx, "end");
        assert!(is_in_view(cx, "ruxtui-command-30"));
        press(cx, "home");
        assert_eq!(cx.debug_bounds("ruxtui-command-1").unwrap(), start);
        press(cx, "end");
        cx.simulate_input("item");
        assert_eq!(cx.debug_bounds("ruxtui-command-1").unwrap(), start);
    }

    #[gpui::test]
    fn the_wheel_moves_the_page_only_at_the_end_of_the_list(cx: &mut TestAppContext) {
        let reached = Rc::new(Cell::new(0));
        let count = reached.clone();
        let cx = draw(cx, move || {
            let count = count.clone();
            div()
                .id("page")
                .on_scroll(move |_, _, _| count.set(count.get() + 1))
                .child(
                    CommandPalette::new("long", "Long")
                        .w(px(300.))
                        .items((0..30).map(|n| CommandItem::new(format!("Item {n}")))),
                )
        });
        let position = cx.debug_bounds("ruxtui-command-list").unwrap().center();
        let mut scroll = |y: f32| {
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(0.), px(y))),
                ..Default::default()
            });
            reached.get()
        };
        assert_eq!(scroll(-50.), 0);
        assert_eq!(scroll(-5000.), 0);
        assert_eq!(scroll(-50.), 1);
    }

    #[gpui::test]
    fn separators_and_empty_groups_hide_during_a_search(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        let before = size_of(cx, "ruxtui-command-list").1;
        // Two headings, two paddings, four rows and the line.
        assert_eq!(before, 2. * 28. + 2. * 8. + 4. * 32. + 1.);
        cx.simulate_input("a");
        assert_eq!(size_of(cx, "ruxtui-command-list").1, 28. + 8. + 3. * 32.);
    }

    #[gpui::test]
    fn items_without_a_group_work(cx: &mut TestAppContext) {
        let log = Log::default();
        let items = log.clone();
        let cx = draw(cx, move || {
            CommandPalette::new("plain", "Plain")
                .w(px(300.))
                .empty("Nothing here.")
                .items(Some(logging(&items, "Only")))
        });
        press(cx, "tab enter");
        assert_eq!(*log.borrow(), ["Only"]);
    }

    #[gpui::test]
    fn survives_items_that_go_away(cx: &mut TestAppContext) {
        let log = Log::default();
        let count = Rc::new(Cell::new(2));
        let (items, shown) = (log.clone(), count.clone());
        let cx = draw(cx, move || {
            let names = ["First", "Second"].into_iter().take(shown.get());
            CommandPalette::new("some", "Some").items(names.map(|name| logging(&items, name)))
        });
        press(cx, "tab end");
        count.set(1);
        cx.update(|window, _| window.refresh());
        press(cx, "enter");
        assert_eq!(*log.borrow(), ["First"]);
    }

    fn a11y_tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn screen_readers_follow_the_highlighted_item(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        let tree = a11y_tree(cx);
        for expected in [
            "\"EditableComboBox\"",
            "\"ListBox\"",
            "\"ListBoxOption\"",
            "\"Commands\"",
            "\"Suggestions\"",
            "\"Billing\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
        assert!(!tree.contains("\"TextInput\""), "the palette speaks for it");
        assert!(!tree.contains("\"active_descendant_focus\": null"));
        cx.simulate_input("zzz");
        let tree = a11y_tree(cx);
        assert!(tree.contains("No results found."));
        assert!(tree.contains("\"active_descendant_focus\": null"));
    }

    struct Page {
        log: Log,
        open: Rc<Cell<bool>>,
        question: Rc<Cell<bool>>,
    }

    impl Page {
        fn element(&self) -> impl IntoElement + use<> {
            let set = |flag: &Rc<Cell<bool>>, value: bool| {
                let flag = flag.clone();
                move |window: &mut Window| {
                    flag.set(value);
                    window.refresh();
                }
            };
            let (show, hide) = (set(&self.open, true), set(&self.open, false));
            let (ask, answer) = (set(&self.question, true), set(&self.question, false));
            // Before the palette in the tree, where its focus moves first.
            div()
                .child(
                    Dialog::new("question", "Sure?")
                        .open(self.question.get())
                        .on_close(move |window, _| answer(window)),
                )
                .child(Button::new("open", "Open").on_click(move |_, window, _| show(window)))
                .child(
                    CommandDialog::new(
                        palette(&self.log).item(
                            CommandItem::new("Ask").on_click(move |_, window, _| ask(window)),
                        ),
                    )
                    .open(self.open.get())
                    .on_close(move |window, _| hide(window))
                    .max_w(px(500.)),
                )
        }
    }

    fn show_dialog(
        cx: &mut TestAppContext,
    ) -> (Log, Rc<Cell<bool>>, Rc<Cell<bool>>, &mut VisualTestContext) {
        let (log, open, question) = (Log::default(), Rc::default(), Rc::default());
        let page = Page {
            log: Rc::clone(&log),
            open: Rc::clone(&open),
            question: Rc::clone(&question),
        };
        let cx = draw(cx, move || page.element());
        press(cx, "tab enter");
        wait(cx, 500);
        assert!(open.get());
        (log, open, question, cx)
    }

    #[gpui::test]
    fn the_dialog_closes_before_the_action(cx: &mut TestAppContext) {
        let (log, open, _, cx) = show_dialog(cx);
        assert_eq!(size_of(cx, "ruxtui-command-dialog").0, 500.);
        cx.simulate_input("bill");
        press(cx, "enter");
        assert_eq!(
            (log.borrow().as_slice(), open.get()),
            (&["Billing"][..], false)
        );
        wait(cx, 500);
        wait(cx, 500);
        assert!(!is_shown(cx, "ruxtui-command-dialog"));

        press(cx, "enter");
        wait(cx, 500);
        assert!(open.get(), "the button has the focus again");
        assert!(is_shown(cx, "ruxtui-command-1"), "the field starts empty");
        click(cx, "ruxtui-command-1");
        assert_eq!((log.borrow().len(), open.get()), (2, false));
    }

    #[gpui::test]
    fn the_list_shrinks_to_fit_a_short_window(cx: &mut TestAppContext) {
        let (_, _, _, cx) = show_dialog(cx);
        cx.simulate_resize(gpui::size(px(600.), px(300.)));
        cx.run_until_parked();
        let panel = cx.debug_bounds("ruxtui-command-dialog").unwrap();
        assert_eq!((panel.top(), panel.bottom()), (px(100.), px(284.)));
        press(cx, "end");
        assert!(is_in_view(cx, "ruxtui-command-7"));
        assert!(cx.debug_bounds("ruxtui-command-7").unwrap().bottom() < panel.bottom());
    }

    #[gpui::test]
    fn escape_and_a_click_outside_close_the_dialog(cx: &mut TestAppContext) {
        let (log, open, _, cx) = show_dialog(cx);
        press(cx, "escape");
        assert!(!open.get());
        wait(cx, 500);
        press(cx, "enter");
        wait(cx, 500);
        assert!(open.get());
        cx.simulate_click(point(px(4.), px(4.)), Modifiers::default());
        assert!(!open.get() && log.borrow().is_empty());
    }

    #[gpui::test]
    fn a_dialog_opened_by_an_item_returns_the_focus(cx: &mut TestAppContext) {
        let (_, open, question, cx) = show_dialog(cx);
        press(cx, "end enter");
        wait(cx, 500);
        assert_eq!((open.get(), question.get()), (false, true));
        press(cx, "escape");
        wait(cx, 500);
        assert!(!question.get(), "the question had the focus");
        press(cx, "enter");
        assert!(open.get(), "the button has the focus again");
    }

    #[gpui::test]
    fn choosing_works_when_nothing_had_the_focus(cx: &mut TestAppContext) {
        let log = Log::default();
        let open = Rc::new(Cell::new(true));
        let (items, shown) = (log.clone(), open.clone());
        let cx = draw(cx, move || {
            let close = shown.clone();
            CommandDialog::new(palette(&items))
                .open(shown.get())
                .on_close(move |window, _| {
                    close.set(false);
                    window.refresh();
                })
        });
        wait(cx, 500);
        press(cx, "enter");
        wait(cx, 500);
        assert_eq!((log.borrow().len(), open.get()), (1, false));
        assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    }
}
