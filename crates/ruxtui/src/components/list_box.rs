use std::{rc::Rc, time::Duration};

use gpui::{
    AbsoluteLength, AnyElement, App, Axis, CursorStyle, Div, ElementId, Entity, FocusHandle,
    Focusable, IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce, Role, SharedString,
    Stateful, StyleRefinement, Styled, Task, Window, canvas, div, point, prelude::*, px, rems,
};

use super::{
    Icon, IconName, Input, LiveRegion, ScrollAxes, Spinner,
    command::{self, Choose, HighlightFirst, HighlightLast, HighlightNext, HighlightPrevious},
    focus, input,
    scroll_area::{self, Scrolling},
    search::{self, Query},
    text_editor,
    virtual_list::destination,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Pause after which typed letters start a new word.
const TYPING_TIMEOUT: Duration = Duration::from_millis(1000);
/// Space kept between the highlighted item and the edges of the list.
const SCROLL_MARGIN: f32 = 4.;

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ManyHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// One row of a [`ListBox`].
///
/// ```
/// # use ruxtui::{Badge, IconName, ListBoxItem};
/// ListBoxItem::new("inbox", "Inbox")
///     .description("ada@example.com")
///     .icon(IconName::Inbox)
///     .trailing(Badge::new("12"));
/// ```
pub struct ListBoxItem {
    value: SharedString,
    title: SharedString,
    description: Option<SharedString>,
    media: Option<AnyElement>,
    trailing: Option<AnyElement>,
    disabled: bool,
}

impl ListBoxItem {
    /// Creates an item. `value` identifies it in the selection and must be unique in
    /// the list. `title` is what it shows, and what the search looks in.
    pub fn new(value: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            title: title.into(),
            description: None,
            media: None,
            trailing: None,
            disabled: false,
        }
    }

    /// Adds a line of text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows an icon before the text.
    pub fn icon(self, icon: IconName) -> Self {
        self.media(Icon::new(icon))
    }

    /// Shows any element before the text, for example an [`Avatar`](super::Avatar).
    /// It replaces the icon.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }

    /// Shows content at the end of the row, such as a count or a time. It is only for
    /// display: do not put controls in it, and keep what a screen reader has to
    /// announce in the title or the description.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    /// When disabled, it takes no clicks and the keyboard skips it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

enum Row {
    Item(ListBoxItem),
    Group(SharedString),
}

/// List of items to select from, always on screen: contacts, sections of a settings
/// window or mail folders.
///
/// It is controlled, like [`Combobox`](super::Combobox): the caller keeps the selected
/// value and updates it in [`on_change`](Self::on_change), or the selected values with
/// [`selected_many`](Self::selected_many) and
/// [`on_change_many`](Self::on_change_many).
///
/// The list is one stop for Tab. Up, Down, Home, End, Page Up and Page Down move
/// through it and scroll, skipping disabled items. With one selection they also select.
/// With several, Space or a click adds and removes an item. Enter or a double click
/// activate an item. Typing goes to the item whose title starts with the text, unless
/// the list has a [search field](Self::searchable).
///
/// Every item is built and laid out on every frame, so it is made for up to a few
/// hundred. For thousands of rows of one height, use
/// [`VirtualList`](super::VirtualList). For actions to search and run, use
/// [`CommandPalette`](super::CommandPalette), and for a field in a form,
/// [`Combobox`](super::Combobox).
///
/// Give it a height with the [`Styled`] methods, for example `.h(px(280.))` or
/// `.max_h(px(280.))`. Without one it is as tall as its items.
///
/// ```
/// # use gpui::{Styled, px};
/// # use ruxtui::{IconName, ListBox, ListBoxItem};
/// ListBox::new("folders", "Folders")
///     .group("Mail")
///     .item(ListBoxItem::new("inbox", "Inbox").icon(IconName::Inbox))
///     .item(ListBoxItem::new("sent", "Sent").icon(IconName::Send))
///     .selected(Some("inbox"))
///     .on_change(|value, _window, _cx| println!("{value}"))
///     .h(px(240.));
/// ```
#[derive(IntoElement)]
pub struct ListBox {
    id: ElementId,
    label: SharedString,
    rows: Vec<Row>,
    selected: Vec<SharedString>,
    multiple: bool,
    search: Option<SharedString>,
    empty: SharedString,
    loading: bool,
    on_change: Option<ChangeHandler>,
    on_change_many: Option<ManyHandler>,
    on_activate: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl ListBox {
    /// Creates an empty list. Screen readers announce `label`. The `id` must be unique
    /// in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            rows: Vec::new(),
            selected: Vec::new(),
            multiple: false,
            search: None,
            empty: "No results found.".into(),
            loading: false,
            on_change: None,
            on_change_many: None,
            on_activate: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an item.
    pub fn item(mut self, item: ListBoxItem) -> Self {
        self.rows.push(Row::Item(item));
        self
    }

    /// Adds several items. An `Option` adds one or none.
    pub fn items(mut self, items: impl IntoIterator<Item = ListBoxItem>) -> Self {
        self.rows.extend(items.into_iter().map(Row::Item));
        self
    }

    /// Starts a section with a heading. It goes on until the next one, and is hidden
    /// while none of its items match the search.
    pub fn group(mut self, label: impl Into<SharedString>) -> Self {
        self.rows.push(Row::Group(label.into()));
        self
    }

    /// Sets the value of the selected item.
    pub fn selected(mut self, value: Option<impl Into<SharedString>>) -> Self {
        self.selected = value.map(Into::into).into_iter().collect();
        self.multiple = false;
        self
    }

    /// Makes it select several items, and sets the values of the selected ones.
    pub fn selected_many(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.selected = values.into_iter().map(Into::into).collect();
        self.multiple = true;
        self
    }

    /// Called with the value of the item the user selected.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with every selected value after the user adds or removes one, in a list
    /// with [`selected_many`](Self::selected_many).
    pub fn on_change_many(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change_many = Some(Rc::new(handler));
        self
    }

    /// Called with the value of the item the user opened, with Enter or a double click.
    pub fn on_activate(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }

    /// Puts a search field above the items, with `placeholder` while it is empty. An
    /// item matches when its title contains every word typed, ignoring case and the
    /// accents of Latin letters.
    ///
    /// Focus stays in the field: the arrows, Home and End still move through the list,
    /// and Escape clears the text.
    pub fn searchable(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search = Some(placeholder.into());
        self
    }

    /// Replaces the message shown when there is no item to show, "No results found."
    pub fn empty(mut self, message: impl Into<SharedString>) -> Self {
        self.empty = message.into();
        self
    }

    /// Shows a spinner in place of the items.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
}

impl Styled for ListBox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct State {
    /// Text for which `active` was chosen.
    query: SharedString,
    /// Value of the item the keyboard is on.
    active: Option<SharedString>,
    /// Selection of the last frame, to notice what the caller selects.
    selected: Vec<SharedString>,
    /// Value of the item that still has to be scrolled into view.
    reveal: Option<SharedString>,
    typed: String,
    forget_typed: Option<Task<()>>,
}

/// What the behavior needs to know about an item.
struct Entry {
    value: SharedString,
    title: SharedString,
    disabled: bool,
}

/// What the rows and the event handlers need.
#[derive(Clone)]
struct Behavior {
    state: Entity<State>,
    input: Option<Entity<Input>>,
    entries: Rc<[Entry]>,
    selected: Rc<[SharedString]>,
    multiple: bool,
    on_change: Option<ChangeHandler>,
    on_change_many: Option<ManyHandler>,
    on_activate: Option<ChangeHandler>,
    scrolling: Scrolling,
}

impl Behavior {
    fn query(&self, cx: &App) -> SharedString {
        match &self.input {
            Some(input) => input.read(cx).value().clone(),
            None => SharedString::default(),
        }
    }

    /// Items that match the search.
    fn matches(&self, cx: &App) -> Vec<usize> {
        let query = Query::new(&self.query(cx));
        (0..self.entries.len())
            .filter(|index| query.matches([self.entries[*index].title.as_ref()]))
            .collect()
    }

    /// Matches the keyboard can reach.
    fn reachable(&self, cx: &App) -> Vec<usize> {
        let mut items = self.matches(cx);
        items.retain(|index| !self.entries[*index].disabled);
        items
    }

    fn position(&self, items: &[usize], value: Option<&SharedString>) -> Option<usize> {
        items
            .iter()
            .position(|index| Some(&self.entries[*index].value) == value)
    }

    /// Keeps the active item on one that can be reached. The key handlers call it too,
    /// because a key can arrive before the frame that shows the last letter.
    fn sync(&self, cx: &mut App) -> Vec<usize> {
        let items = self.reachable(cx);
        let query = self.query(cx);
        let state = self.state.read(cx);
        let searched = state.query != query;
        let lost = self.position(&items, state.active.as_ref()).is_none();
        if !searched && !lost {
            return items;
        }
        // A new search goes to its first match. Without one, the active item stays, or
        // else it is the selected one.
        let first_match = searched && !Query::new(&query).is_empty();
        let kept = self.position(&items, state.active.as_ref());
        let selected = items
            .iter()
            .position(|index| self.selected.contains(&self.entries[*index].value));
        let next = kept
            .or(selected)
            .filter(|_| !first_match)
            .and_then(|position| items.get(position))
            .or_else(|| items.first())
            .map(|index| self.entries[*index].value.clone());
        self.state.update(cx, |state, _| {
            state.query = query;
            state.reveal = next.clone();
            state.active = next;
        });
        items
    }

    /// Goes to what the caller has selected since the last frame.
    fn follow_selection(&self, cx: &mut App) {
        let state = self.state.read(cx);
        if *state.selected == *self.selected {
            return;
        }
        let added = self
            .selected
            .iter()
            .find(|value| !state.selected.contains(value))
            .and_then(|value| self.entries.iter().find(|entry| entry.value == *value));
        let added = added.map(|entry| (entry.value.clone(), entry.disabled));
        self.state.update(cx, |state, _| {
            state.selected = self.selected.to_vec();
            if let Some((value, disabled)) = added
                && state.active.as_ref() != Some(&value)
            {
                if !disabled {
                    state.active = Some(value.clone());
                }
                state.reveal = Some(value);
            }
        });
    }

    fn move_to(&self, index: usize, window: &mut Window, cx: &mut App) {
        let value = self.entries[index].value.clone();
        self.state.update(cx, |state, cx| {
            state.active = Some(value.clone());
            state.reveal = Some(value.clone());
            cx.notify();
        });
        if !self.multiple {
            self.select(&value, window, cx);
        }
    }

    /// Selects the value, or adds and removes it in a list that selects several.
    fn select(&self, value: &SharedString, window: &mut Window, cx: &mut App) {
        if self.multiple {
            let Some(on_change) = &self.on_change_many else {
                return;
            };
            let mut values = self.selected.to_vec();
            match values.iter().position(|selected| selected == value) {
                Some(index) => drop(values.remove(index)),
                None => values.push(value.clone()),
            }
            on_change(&values, window, cx);
        } else if let Some(on_change) = &self.on_change
            && self.selected.first() != Some(value)
        {
            on_change(value, window, cx);
        }
    }

    fn activate(&self, value: &SharedString, window: &mut Window, cx: &mut App) {
        if let Some(on_activate) = &self.on_activate {
            on_activate(value, window, cx);
        }
    }

    /// Enter on the active item.
    fn choose(&self, window: &mut Window, cx: &mut App) {
        self.sync(cx);
        let Some(value) = self.state.read(cx).active.clone() else {
            return;
        };
        if !self.multiple || self.on_activate.is_none() {
            self.select(&value, window, cx);
        }
        self.activate(&value, window, cx);
    }

    /// Items that fit in the view, at least one.
    fn page(&self, shown: usize, cx: &App) -> usize {
        let scroll = self.scrolling.handle(cx);
        let view = scroll.bounds().size.height;
        let content = view + scroll.max_offset().y;
        if content <= Pixels::ZERO {
            return 1;
        }
        ((view / content * shown as f32) as usize).max(1)
    }

    /// Moves with the name of a navigation key. Returns false for other keys.
    fn navigate(&self, key: &str, window: &mut Window, cx: &mut App) -> bool {
        let items = self.sync(cx);
        let active = self.state.read(cx).active.clone();
        let position = self.position(&items, active.as_ref());
        let page = self.page(self.matches(cx).len(), cx);
        let Some(next) = destination(key, position, items.len(), page) else {
            return false;
        };
        self.move_to(items[next], window, cx);
        true
    }

    /// The next item whose title starts with what was typed. The same letter again
    /// goes to the next one, and a longer text can stay on the active one.
    fn type_letters(&self, letters: &str, window: &mut Window, cx: &mut App) -> bool {
        let items = self.sync(cx);
        let state = self.state.read(cx);
        let typed = search::fold(&format!("{}{letters}", state.typed));
        let Some(first) = typed.chars().next() else {
            return false;
        };
        let repeated = typed.chars().all(|letter| letter == first);
        let prefix = if repeated {
            first.to_string()
        } else {
            typed.clone()
        };
        let active = self.position(&items, state.active.as_ref());
        let start = active.map_or(0, |position| position + usize::from(repeated));
        let found = (0..items.len())
            .map(|step| items[(start + step) % items.len()])
            .find(|index| search::fold(&self.entries[*index].title).starts_with(&prefix));
        let Some(index) = found else {
            return false;
        };
        let state = self.state.clone();
        let forget = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(TYPING_TIMEOUT).await;
            // Only fails if the window has just been closed.
            let _ = cx.update(|_, cx| state.update(cx, |state, _| state.typed.clear()));
        });
        self.state.update(cx, |state, _| {
            state.typed = typed;
            state.forget_typed = Some(forget);
        });
        self.move_to(index, window, cx);
        true
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return;
        }
        if self.sync(cx).is_empty() {
            if self.input.is_none() {
                self.scrolling.on_key_down(event, cx);
            }
            return;
        }
        // With a search field, the letters and the space are text.
        let typing = self.input.is_none() && !self.state.read(cx).typed.is_empty();
        let handled = match key {
            "space" if self.input.is_none() => {
                if !(typing && self.type_letters(" ", window, cx))
                    && !event.is_held
                    && let Some(value) = self.state.read(cx).active.clone()
                {
                    self.select(&value, window, cx);
                }
                true
            }
            "enter" if !modifiers.shift => {
                if !event.is_held {
                    self.choose(window, cx);
                }
                true
            }
            _ if !modifiers.shift && self.navigate(key, window, cx) => true,
            _ => {
                let letters = keystroke.key_char.as_deref().unwrap_or(key);
                self.input.is_none()
                    && letters.chars().count() == 1
                    && self.type_letters(letters, window, cx)
            }
        };
        if handled {
            cx.stop_propagation();
        }
    }

    /// Scrolls the list just enough to show the item it is in. The first item also
    /// shows the heading above it.
    fn revealer(&self, is_first: bool) -> impl IntoElement + use<> {
        let (state, scrolling) = (self.state.clone(), self.scrolling.clone());
        canvas(
            move |bounds, window, cx| {
                state.update(cx, |state, _| state.reveal = None);
                let scroll = scrolling.handle(cx);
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

    fn row(
        &self,
        index: usize,
        item: ListBoxItem,
        is_first: bool,
        focus_visible: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let state = self.state.read(cx);
        let is_active = !item.disabled && state.active.as_ref() == Some(&item.value);
        let is_selected = self.selected.contains(&item.value);
        let reveal = state.reveal.as_ref() == Some(&item.value);
        let theme = cx.theme();
        let colors = &theme.colors;
        let hover = colors.muted.opacity(0.5);
        // The muted color misses AA on the fill of the selection.
        let detail = if is_selected {
            colors.foreground
        } else {
            colors.muted_foreground
        };
        // With one selection, the fill of the selected item already shows where the
        // keyboard is.
        let ringed = focus_visible && is_active && (self.multiple || !is_selected);
        let (click, disabled) = (self.clone(), item.disabled);
        let value = item.value.clone();

        div()
            .id(index)
            .role(Role::ListBoxOption)
            .aria_label(item.title.clone())
            .when_some(item.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .aria_selected(is_selected)
            .when(disabled, |this| {
                this.a11y_synthetic_children(|tree| tree.parent_node().set_disabled())
            })
            .when(is_active, |this| this.aria_active_descendant())
            .debug_selector(move || format!("ruxtui-list-box-{index}"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::SM)
            .px(space::SM)
            .py(rems(0.375))
            .rounded(theme.radius_sm())
            .when(is_selected, |this| this.bg(colors.muted))
            .when(ringed, |this| {
                this.child(focus::inner_ring(colors.ring).rounded(theme.radius_sm()))
            })
            .map(|this| {
                if disabled {
                    return this.opacity(0.5).cursor(CursorStyle::Arrow);
                }
                this.cursor_pointer()
                    .when(!is_selected, |this| {
                        this.hover(move |style| style.bg(hover))
                    })
                    .on_click(move |event, window, cx| {
                        click.state.update(cx, |state, cx| {
                            state.active = Some(value.clone());
                            cx.notify();
                        });
                        click.select(&value, window, cx);
                        if event.click_count() == 2 {
                            click.activate(&value, window, cx);
                        }
                    })
            })
            .children(item.media.map(|media| div().flex_none().child(media)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .when(item.description.is_some(), |this| {
                                this.font_weight(weight::MEDIUM)
                            })
                            .child(item.title),
                    )
                    .children(item.description.map(|description| {
                        div()
                            .truncate()
                            .text_token(text::XS)
                            .text_color(detail)
                            .child(description)
                    })),
            )
            .children(item.trailing.map(|trailing| {
                div()
                    .flex_none()
                    .text_token(text::XS)
                    .text_color(detail)
                    .child(trailing)
            }))
            .when(self.multiple, |this| {
                this.child(
                    div()
                        .flex_none()
                        .size(rems(1.))
                        .when(is_selected, |this| this.child(Icon::new(IconName::Check))),
                )
            })
            .when(reveal, |this| this.child(self.revealer(is_first)))
    }
}

/// The element that screen readers see as the list box.
fn list_box(element: Stateful<Div>, label: SharedString, multiple: bool) -> Stateful<Div> {
    element
        .role(Role::ListBox)
        .aria_label(label)
        .when(multiple, |this| {
            // GPUI has no builder for it.
            this.a11y_synthetic_children(|tree| tree.parent_node().set_multiselectable())
        })
}

impl RenderOnce for ListBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let state = window.use_keyed_state((id.clone(), "list-box"), cx, |_, _| State::default());
        let input = self.search.map(|placeholder| {
            let label = self.label.clone();
            let input = window
                .use_keyed_state((id.clone(), "search"), cx, |_, cx| {
                    cx.new(|cx| Input::new(label, cx))
                })
                .read(cx)
                .clone();
            input.update(cx, |input, _| {
                input.placeholder = placeholder;
                input.grouped = Some((rems(0.375), ControlSize::PADDING));
                input.focused_by_parent = true;
            });
            input
        });
        let entries = self.rows.iter().filter_map(|row| match row {
            Row::Item(item) if !self.loading => Some(Entry {
                value: item.value.clone(),
                title: item.title.clone(),
                disabled: item.disabled,
            }),
            _ => None,
        });
        let behavior = Behavior {
            state,
            input: input.clone(),
            entries: entries.collect(),
            selected: self.selected.into(),
            multiple: self.multiple,
            on_change: self.on_change,
            on_change_many: self.on_change_many,
            on_activate: self.on_activate,
            scrolling: Scrolling::new(&id, ScrollAxes::Vertical, window, cx),
        };
        let reachable = behavior.sync(cx);
        if !self.loading {
            behavior.follow_selection(cx);
        }

        let focus: FocusHandle = match &input {
            Some(input) => input.focus_handle(cx),
            None => {
                let stop = !reachable.is_empty() || behavior.scrolling.overflows(cx);
                focus::handle(&id, window, cx).tab_stop(stop)
            }
        };
        let focus_visible = focus::is_visible(&focus, window);

        let matches = behavior.matches(cx);
        let count = matches.len();
        let mut positions = matches.iter().copied().zip(1..).peekable();
        let mut parts: Vec<AnyElement> = Vec::new();
        let mut heading = None;
        let mut items: Vec<AnyElement> = Vec::new();
        let mut index = 0;
        for (place, row) in self.rows.into_iter().enumerate() {
            match row {
                Row::Item(item) if !self.loading => {
                    if let Some((_, position)) = positions.next_if(|(found, _)| *found == index) {
                        let row = behavior.row(index, item, position == 1, focus_visible, cx);
                        items.push(
                            row.aria_position_in_set(position)
                                .aria_size_of_set(count)
                                .into_any_element(),
                        );
                    }
                    index += 1;
                }
                Row::Group(label) if !self.loading => {
                    parts.extend(command::section(
                        heading.take(),
                        std::mem::take(&mut items),
                        cx,
                    ));
                    heading = Some((place, label));
                }
                Row::Item(_) | Row::Group(_) => {}
            }
        }
        parts.extend(command::section(heading, items, cx));

        let message = if count == 0 && !self.loading {
            self.empty
        } else {
            SharedString::default()
        };
        let status = LiveRegion::around(
            "empty",
            message.clone(),
            div().when(!message.is_empty(), |this| {
                this.debug_selector(|| "ruxtui-list-box-empty".into())
                    .flex_none()
                    .py(space::XL)
                    .px(space::SM)
                    .text_center()
                    .child(message)
            }),
        );

        let scroll = div()
            .id("scroll")
            .flex()
            .flex_col()
            .flex_auto()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&behavior.scrolling.handle(cx))
            .children(parts)
            .when(self.loading, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .py(space::XL)
                        .child(Spinner::new("loading", "Loading")),
                )
            })
            .child(status);
        let scroll = if input.is_some() {
            list_box(scroll, self.label.clone(), self.multiple)
        } else {
            scroll
        };
        let wheel = behavior.scrolling.clone();
        let region = div()
            .id("region")
            .relative()
            .flex()
            .flex_col()
            .flex_auto()
            .min_h_0()
            // Runs after the items have moved, because it is behind them.
            .on_scroll(move |_, _, cx| wheel.after_wheel(cx))
            .child(scroll)
            .child(behavior.scrolling.bars(&focus));

        let theme = cx.theme();
        let colors = &theme.colors;
        let mut root = div()
            .id(id)
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .text_token(text::BASE);
        root.style().refine(&self.style);
        let keys = behavior.clone();

        let Some(input) = input else {
            let ring = colors.ring.opacity(0.5);
            let radius = self
                .style
                .corner_radii
                .top_left
                .map_or(Pixels::ZERO, |radius: AbsoluteLength| {
                    radius.to_pixels(window.rem_size())
                });
            let root = list_box(root, self.label, self.multiple)
                .child(region)
                .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx));
            // After the scrollbar, which would take its own request to be shown.
            return focus::track(root, &focus, cx)
                .when(focus_visible, |this| this.child(focus::ring(ring, radius)));
        };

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
            .border_color(if focus_visible {
                colors.ring
            } else {
                colors.input.opacity(0.3)
            })
            .bg(colors.input.opacity(0.3))
            .debug_selector(|| "ruxtui-list-box-search".into())
            .child(Icon::new(IconName::Search).color(colors.muted_foreground))
            .child(div().flex_1().min_w_0().h_full().child(input.clone()));
        let navigate = |key: &'static str| {
            let behavior = behavior.clone();
            move |window: &mut Window, cx: &mut App| {
                behavior.navigate(key, window, cx);
            }
        };
        let (previous, next) = (navigate("up"), navigate("down"));
        let (first, last) = (navigate("home"), navigate("end"));
        let choose = behavior.clone();
        let cleared = input.clone();
        let root = root.child(field).child(region);
        // After the scrollbar, which would take its own request to be shown.
        let root = focus::track(root, &focus, cx);
        // The root has the focus and passes the keys on to the field: screen readers
        // only follow the active item inside the element that has the focus.
        input
            .update(cx, |_, cx| text_editor::with_keys(root, cx))
            .role(Role::EditableComboBox)
            .aria_label(self.label)
            .aria_expanded(count > 0)
            .aria_value(input.read(cx).value().clone())
            .aria_placeholder(input.read(cx).placeholder.clone())
            .key_context(format!("{} {}", input::KEY_CONTEXT, command::KEY_CONTEXT).as_str())
            .on_action(move |_: &HighlightPrevious, window, cx| previous(window, cx))
            .on_action(move |_: &HighlightNext, window, cx| next(window, cx))
            .on_action(move |_: &HighlightFirst, window, cx| first(window, cx))
            .on_action(move |_: &HighlightLast, window, cx| last(window, cx))
            .on_action(move |_: &Choose, window, cx| choose.choose(window, cx))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key != "escape" {
                    keys.on_key_down(event, window, cx);
                } else if !cleared.read(cx).value().is_empty() {
                    cleared.update(cx, |input, cx| input.set_value("", cx));
                    cx.stop_propagation();
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        MouseButton, MouseDownEvent, MouseUpEvent, ScrollDelta, ScrollEvent, TestAppContext,
        VisualTestContext,
    };

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, measure, press, wait},
    };

    const NAMES: [&str; 6] = ["Ada", "Alan", "Grace", "Joan", "São Paulo", "San Jose"];

    #[derive(Clone)]
    struct Probe {
        /// How many items `item0`, `item1` and so on there are, instead of the names.
        numbered: Rc<Cell<Option<usize>>>,
        disabled: Rc<RefCell<Vec<usize>>>,
        selected: Rc<RefCell<Vec<SharedString>>>,
        activated: Rc<RefCell<Vec<SharedString>>>,
        changes: Rc<Cell<usize>>,
        loading: Rc<Cell<bool>>,
        multiple: bool,
        searchable: bool,
        activates: bool,
    }

    impl Probe {
        fn new() -> Self {
            Self {
                numbered: Rc::default(),
                disabled: Rc::default(),
                selected: Rc::default(),
                activated: Rc::default(),
                changes: Rc::default(),
                loading: Rc::default(),
                multiple: false,
                searchable: false,
                activates: true,
            }
        }

        fn many() -> Self {
            Self {
                multiple: true,
                ..Self::new()
            }
        }

        fn searching() -> Self {
            Self {
                searchable: true,
                ..Self::new()
            }
        }

        fn list(&self) -> ListBox {
            let mut list = ListBox::new("list", "People").w(px(200.)).h(px(200.));
            let disabled = self.disabled.borrow();
            let item = |index: usize, name: SharedString| {
                ListBoxItem::new(name.clone(), name).disabled(disabled.contains(&index))
            };
            match self.numbered.get() {
                Some(count) => {
                    list = list.items((0..count).map(|n| item(n, format!("item{n}").into())));
                }
                None => {
                    for (index, name) in NAMES.into_iter().enumerate() {
                        if index == 0 {
                            list = list.group("First");
                        } else if index == 4 {
                            list = list.group("Places");
                        }
                        list = list.item(item(index, name.into()));
                    }
                }
            }
            let (selected, changes) = (self.selected.clone(), self.changes.clone());
            if self.multiple {
                list = list
                    .selected_many(self.selected.borrow().clone())
                    .on_change_many(move |values, window, _| {
                        *selected.borrow_mut() = values.to_vec();
                        changes.set(changes.get() + 1);
                        window.refresh();
                    });
            } else {
                list = list
                    .selected(self.selected.borrow().first().cloned())
                    .on_change(move |value, window, _| {
                        *selected.borrow_mut() = vec![value.clone()];
                        changes.set(changes.get() + 1);
                        window.refresh();
                    });
            }
            if self.activates {
                let activated = self.activated.clone();
                list = list.on_activate(move |value, _, _| {
                    activated.borrow_mut().push(value.clone());
                });
            }
            if self.searchable {
                list = list.searchable("Search");
            }
            list.loading(self.loading.get())
        }

        fn open<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            let probe = self.clone();
            draw(cx, move || {
                div().child(probe.list()).child(Button::new("next", "Next"))
            })
        }

        fn select(&self, values: &[&'static str], cx: &mut VisualTestContext) {
            *self.selected.borrow_mut() = values.iter().map(|value| (*value).into()).collect();
            redraw(cx);
        }

        fn selected(&self) -> Vec<SharedString> {
            self.selected.borrow().clone()
        }
    }

    fn redraw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        redraw(cx);
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    /// Whether the item is completely inside the list, which is 200px tall.
    fn in_view(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        let bounds = cx.debug_bounds(selector).expect("painted");
        bounds.top() >= px(0.) && bounds.bottom() <= px(200.)
    }

    fn double_click(cx: &mut VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).expect("painted").center();
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
    }

    #[gpui::test]
    fn arrows_select_and_skip_disabled_items(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.disabled.borrow_mut().extend([0, 2, 5]);
        let cx = probe.open(cx);
        press(cx, "tab");
        assert!(probe.selected().is_empty(), "focus alone selects nothing");
        for (key, expected) in [
            ("down", "Joan"),
            ("up", "Alan"),
            ("up", "Alan"),
            ("end", "São Paulo"),
            ("down", "São Paulo"),
            ("home", "Alan"),
            ("pagedown", "São Paulo"),
            ("pageup", "Alan"),
        ] {
            press(cx, key);
            assert_eq!(probe.selected(), [expected], "{key}");
        }
        let changes = probe.changes.get();
        press(cx, "up left ctrl-down shift-down");
        assert_eq!(probe.changes.get(), changes);
    }

    #[gpui::test]
    fn space_and_enter_act_on_the_active_item(cx: &mut TestAppContext) {
        let probe = Probe::new();
        let cx = probe.open(cx);
        press(cx, "tab space");
        assert_eq!(probe.selected(), ["Ada"]);
        probe.select(&[], cx);
        press(cx, "enter");
        assert_eq!(probe.selected(), ["Ada"]);
        assert_eq!(*probe.activated.borrow(), ["Ada"]);
    }

    #[gpui::test]
    fn a_click_selects_and_a_double_click_activates(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.disabled.borrow_mut().push(1);
        let cx = probe.open(cx);
        click(cx, "ruxtui-list-box-1");
        assert!(probe.selected().is_empty(), "disabled");
        click(cx, "ruxtui-list-box-2");
        assert_eq!(probe.selected(), ["Grace"]);
        assert!(probe.activated.borrow().is_empty());
        double_click(cx, "ruxtui-list-box-3");
        assert_eq!(probe.selected(), ["Joan"]);
        assert_eq!(*probe.activated.borrow(), ["Joan"]);
        press(cx, "up");
        assert_eq!(probe.selected(), ["Grace"], "the click took focus");
    }

    #[gpui::test]
    fn several_items_are_added_and_removed(cx: &mut TestAppContext) {
        let probe = Probe::many();
        let cx = probe.open(cx);
        press(cx, "tab down down");
        assert_eq!(probe.changes.get(), 0, "the arrows only move");
        press(cx, "space");
        press(cx, "down space");
        assert_eq!(probe.selected(), ["Grace", "Joan"]);
        press(cx, "space");
        assert_eq!(probe.selected(), ["Grace"]);
        click(cx, "ruxtui-list-box-0");
        assert_eq!(probe.selected(), ["Grace", "Ada"]);
        press(cx, "enter");
        assert_eq!(*probe.activated.borrow(), ["Ada"]);
        assert_eq!(probe.selected(), ["Grace", "Ada"]);
    }

    #[gpui::test]
    fn enter_adds_an_item_when_there_is_nothing_to_activate(cx: &mut TestAppContext) {
        let probe = Probe {
            activates: false,
            ..Probe::many()
        };
        let cx = probe.open(cx);
        press(cx, "tab enter");
        assert_eq!(probe.selected(), ["Ada"]);
    }

    #[gpui::test]
    fn a_list_without_handlers_still_moves(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ListBox::new("single", "One")
                .item(ListBoxItem::new("a", "A"))
                .item(ListBoxItem::new("b", "B"))
        });
        press(cx, "tab down space enter");
        let cx = draw(&mut cx.cx, || {
            ListBox::new("many", "Many")
                .selected_many(["a"])
                .item(ListBoxItem::new("a", "A"))
        });
        press(cx, "tab space");
    }

    #[gpui::test]
    fn typing_goes_to_the_item_that_starts_with_it(cx: &mut TestAppContext) {
        let probe = Probe::new();
        let cx = probe.open(cx);
        press(cx, "tab a");
        assert_eq!(probe.selected(), ["Alan"], "after the active one");
        press(cx, "a");
        assert_eq!(probe.selected(), ["Ada"], "the same letter goes on");
        wait(cx, 1100);
        press(cx, "s a o");
        assert_eq!(probe.selected(), ["São Paulo"], "accents do not count");
        wait(cx, 1100);
        press(cx, "s a n space j");
        assert_eq!(probe.selected(), ["San Jose"]);
        wait(cx, 1100);
        let changes = probe.changes.get();
        press(cx, "z");
        assert_eq!(probe.changes.get(), changes);
    }

    #[gpui::test]
    fn the_keyboard_scrolls_to_the_active_item(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.numbered.set(Some(40));
        let cx = probe.open(cx);
        press(cx, "tab end");
        redraw(cx);
        assert!(in_view(cx, "ruxtui-list-box-39"));
        press(cx, "pageup");
        redraw(cx);
        assert_ne!(probe.selected(), ["item39"]);
        assert_ne!(probe.selected(), ["item38"], "a page, not one item");
        press(cx, "home");
        redraw(cx);
        assert!(in_view(cx, "ruxtui-list-box-0"));
    }

    #[gpui::test]
    fn shows_the_selection_of_the_caller(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.numbered.set(Some(40));
        probe.selected.borrow_mut().push("item30".into());
        let cx = probe.open(cx);
        redraw(cx);
        assert!(in_view(cx, "ruxtui-list-box-30"), "when it opens");
        probe.select(&["item2"], cx);
        redraw(cx);
        assert!(in_view(cx, "ruxtui-list-box-2"));
        press(cx, "tab down");
        assert_eq!(probe.selected(), ["item3"], "the keys go on from it");
        probe.disabled.borrow_mut().push(35);
        probe.select(&["item35"], cx);
        redraw(cx);
        assert!(in_view(cx, "ruxtui-list-box-35"), "also a disabled one");
        press(cx, "down");
        assert_eq!(probe.selected(), ["item4"]);
    }

    #[gpui::test]
    fn the_wheel_does_not_move_back_to_the_selection(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.numbered.set(Some(40));
        let cx = probe.open(cx);
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-300.))),
            ..Default::default()
        });
        redraw(cx);
        assert!(!in_view(cx, "ruxtui-list-box-0"));
    }

    #[gpui::test]
    fn the_list_is_one_stop_for_tab(cx: &mut TestAppContext) {
        let probe = Probe::new();
        let cx = probe.open(cx);
        press(cx, "tab down tab down");
        assert_eq!(probe.changes.get(), 1);
        press(cx, "shift-tab down");
        assert_eq!(probe.changes.get(), 2);
    }

    #[gpui::test]
    fn the_search_filters_the_items(cx: &mut TestAppContext) {
        let probe = Probe::searching();
        probe.selected.borrow_mut().push("Grace".into());
        let cx = probe.open(cx);
        press(cx, "tab");
        cx.simulate_input("sa");
        assert_eq!(probe.changes.get(), 0, "typing selects nothing");
        assert!(cx.debug_bounds("ruxtui-list-box-0").is_none());
        assert!(cx.debug_bounds("ruxtui-list-box-4").is_some());
        press(cx, "enter");
        assert_eq!(probe.selected(), ["São Paulo"], "the first match");
        assert_eq!(*probe.activated.borrow(), ["São Paulo"]);
        press(cx, "down");
        assert_eq!(probe.selected(), ["San Jose"]);
        press(cx, "home");
        assert_eq!(probe.selected(), ["São Paulo"]);
        press(cx, "end");
        assert_eq!(probe.selected(), ["San Jose"]);
        press(cx, "up pagedown");
        assert_eq!(probe.selected(), ["San Jose"]);
        press(cx, "escape");
        assert!(cx.debug_bounds("ruxtui-list-box-0").is_some());
        press(cx, "escape up");
        assert_eq!(
            probe.selected(),
            ["São Paulo"],
            "it stayed on the selection"
        );
    }

    #[gpui::test]
    fn a_search_with_several_selections(cx: &mut TestAppContext) {
        let probe = Probe {
            searchable: true,
            activates: false,
            ..Probe::many()
        };
        probe.selected.borrow_mut().push("Ada".into());
        let cx = probe.open(cx);
        press(cx, "tab");
        cx.simulate_input("jo");
        press(cx, "enter");
        assert_eq!(probe.selected(), ["Ada", "Joan"], "hidden ones stay");
        press(cx, "space");
        assert_eq!(probe.selected(), ["Ada", "Joan"], "a space is text");
    }

    #[gpui::test]
    fn says_when_nothing_matches(cx: &mut TestAppContext) {
        let probe = Probe::searching();
        let cx = probe.open(cx);
        assert!(cx.debug_bounds("ruxtui-list-box-empty").is_none());
        press(cx, "tab");
        cx.simulate_input("zzz");
        assert!(cx.debug_bounds("ruxtui-list-box-empty").is_some());
        press(cx, "down enter");
        assert!(probe.selected().is_empty());
        assert!(tree(cx).contains("No results found."));
    }

    #[gpui::test]
    fn a_list_with_nothing_to_reach(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.numbered.set(Some(0));
        let cx = probe.open(cx);
        assert!(cx.debug_bounds("ruxtui-list-box-empty").is_some());
        press(cx, "tab down enter a");
        assert_eq!(probe.changes.get(), 0);
        probe.numbered.set(Some(40));
        probe.disabled.borrow_mut().extend(0..40);
        redraw(cx);
        redraw(cx);
        cx.update(|window, cx| window.blur(cx));
        press(cx, "tab end");
        redraw(cx);
        assert!(in_view(cx, "ruxtui-list-box-39"), "still scrolls");
        assert_eq!(probe.changes.get(), 0);
    }

    #[gpui::test]
    fn loading_shows_a_spinner_instead_of_the_items(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.loading.set(true);
        probe.selected.borrow_mut().push("Grace".into());
        let cx = probe.open(cx);
        assert!(cx.debug_bounds("ruxtui-list-box-0").is_none());
        assert!(cx.debug_bounds("ruxtui-list-box-empty").is_none());
        assert!(tree(cx).contains("Loading"));
        probe.loading.set(false);
        redraw(cx);
        press(cx, "tab down");
        assert_eq!(probe.selected(), ["Joan"]);
    }

    #[gpui::test]
    fn is_as_tall_as_its_content(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ListBox::new("list", "Folders")
                .w(px(200.))
                .group("Mail")
                .item(ListBoxItem::new("inbox", "Inbox").icon(IconName::Inbox))
                .items(Some(
                    ListBoxItem::new("sent", "Sent")
                        .description("Yesterday")
                        .trailing("3"),
                ))
        });
        // Padding of the section, heading, one line and two lines.
        assert_eq!(measure(cx), (200., 8. + 28. + 32. + 48.));
    }

    #[gpui::test]
    fn screen_readers_get_the_list_and_its_items(cx: &mut TestAppContext) {
        let probe = Probe::new();
        probe.disabled.borrow_mut().push(1);
        probe.selected.borrow_mut().push("Grace".into());
        let cx = probe.open(cx);
        press(cx, "tab");
        let tree = tree(cx);
        for expected in [
            "\"ListBox\"",
            "\"ListBoxOption\"",
            "\"Group\"",
            "\"Places\"",
            "\"size_of_set\": 6",
            "\"position_in_set\": 3",
            "\"selected\": true",
        ] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "{tree}"
        );
    }

    #[gpui::test]
    fn screen_readers_follow_the_active_item_from_the_search_field(cx: &mut TestAppContext) {
        let probe = Probe {
            searchable: true,
            ..Probe::many()
        };
        let cx = probe.open(cx);
        press(cx, "tab");
        let tree = tree(cx);
        for expected in ["\"EditableComboBox\"", "\"ListBox\""] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "{tree}"
        );
    }

    #[gpui::test]
    fn tab_scrolls_an_outer_area_to_the_whole_list(cx: &mut TestAppContext) {
        for searchable in [false, true] {
            let probe = Probe {
                searchable,
                ..Probe::new()
            };
            probe.numbered.set(Some(40));
            probe.selected.borrow_mut().push("item30".into());
            let inner = probe.clone();
            let cx = draw(cx, move || {
                crate::ScrollArea::new("outer", "Outer")
                    .h(px(250.))
                    .child(div().h(px(300.)))
                    .child(inner.list())
            });
            redraw(cx);
            press(cx, "tab tab");
            redraw(cx);
            redraw(cx);
            let item = cx.debug_bounds("ruxtui-list-box-30").expect("painted");
            assert!(
                item.top() >= px(0.) && item.bottom() <= px(250.),
                "{searchable}: {item:?}"
            );
        }
    }

    #[gpui::test]
    fn draws_every_state_in_the_dark(cx: &mut TestAppContext) {
        let probe = Probe::many();
        probe.selected.borrow_mut().push("Ada".into());
        let cx = probe.open(cx);
        cx.update(|_, cx| crate::Theme::dark().apply(cx));
        press(cx, "tab down");
        assert!(cx.debug_bounds("ruxtui-list-box-1").is_some());
    }
}
