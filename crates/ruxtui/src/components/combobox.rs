use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Point, RenderOnce, Role, ScrollHandle, SharedString, Styled,
    Subscription, Window, div, prelude::*, px, rems,
};

use super::{
    Align, Icon, IconName, Input, InputChange, LiveRegion, Popover, focus,
    input::{End, Home},
    picker_field::PickerField,
    presence,
    search::Query,
};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{ControlSize, space},
};

/// The popup is 288px tall and the search takes 36px of it.
const MAX_LIST_HEIGHT: f32 = 252.;
/// Side of the button that clears, in rem.
const CLEAR: f32 = 1.5;

type ChangeHandler = Rc<dyn Fn(&Option<usize>, &mut Window, &mut App)>;
type ManyChangeHandler = Rc<dyn Fn(&[usize], &mut Window, &mut App)>;

#[derive(Clone)]
enum Selection {
    One(Option<usize>),
    /// In the order of the options.
    Many(Vec<usize>),
}

impl Selection {
    fn indexes(&self) -> &[usize] {
        match self {
            Self::One(index) => index.as_slice(),
            Self::Many(indexes) => indexes,
        }
    }

    fn contains(&self, index: usize) -> bool {
        self.indexes().contains(&index)
    }
}

struct State {
    open: bool,
    query: Entity<Input>,
    /// Option the keyboard or the mouse is on. Without one, it is the first match.
    active: Option<usize>,
    scroll: ScrollHandle,
    _query_changes: Subscription,
}

/// [`Select`](super::Select) with a search, for long lists. It picks one option or
/// several.
///
/// It is controlled: the caller keeps the index of the selected option, passes it to
/// [`selected`](Self::selected) and updates it in [`on_change`](Self::on_change). To pick
/// several, use [`selected_many`](Self::selected_many) and
/// [`on_change_many`](Self::on_change_many) instead. It fills the width of its container.
///
/// Up, Down, Enter and Space open the list, and so does typing, which already searches.
/// While it is open the focus stays in the search: Up, Down, Home and End move through
/// the options, Enter picks, and Escape or Tab close it. Picking one option closes the
/// list. With several, it stays open and another pick removes the option.
///
/// ```
/// # use ruxtui::Combobox;
/// Combobox::new("language", "Language")
///     .placeholder("Choose a language")
///     .options(["Go", "Python", "Rust", "TypeScript"])
///     .selected(Some(2))
///     .on_change(|index, _window, _cx| println!("{index:?}"));
/// ```
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    search_placeholder: SharedString,
    empty_message: SharedString,
    options: Rc<[SharedString]>,
    disabled_options: Box<dyn Fn(&usize) -> bool>,
    selection: Selection,
    size: ControlSize,
    clearable: bool,
    disabled: bool,
    invalid: bool,
    on_change: Option<ChangeHandler>,
    on_change_many: Option<ManyChangeHandler>,
}

impl Combobox {
    /// Creates a combobox without options. Screen readers announce `label`. The `id` must
    /// be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: SharedString::default(),
            search_placeholder: "Search...".into(),
            empty_message: "No results".into(),
            options: Rc::new([]),
            disabled_options: Box::new(|_| false),
            selection: Selection::One(None),
            size: ControlSize::default(),
            clearable: false,
            disabled: false,
            invalid: false,
            on_change: None,
            on_change_many: None,
        }
    }

    /// Text shown while nothing is selected.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Text shown while the search is empty. By default it is "Search...".
    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search_placeholder = placeholder.into();
        self
    }

    /// Text shown when no option matches the search. By default it is "No results".
    pub fn empty_message(mut self, message: impl Into<SharedString>) -> Self {
        self.empty_message = message.into();
        self
    }

    /// Sets the options, in the order they appear.
    pub fn options<T: Into<SharedString>>(mut self, options: impl IntoIterator<Item = T>) -> Self {
        self.options = options.into_iter().map(Into::into).collect();
        self
    }

    /// Disables the options for whose index `filter` returns `true`.
    pub fn disabled_options(mut self, filter: impl Fn(&usize) -> bool + 'static) -> Self {
        self.disabled_options = Box::new(filter);
        self
    }

    /// Sets the index of the selected option.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selection = Selection::One(index);
        self
    }

    /// Makes it pick several options, and sets the indexes of the selected ones.
    pub fn selected_many(mut self, indexes: impl IntoIterator<Item = usize>) -> Self {
        let mut indexes: Vec<_> = indexes.into_iter().collect();
        indexes.sort_unstable();
        indexes.dedup();
        self.selection = Selection::Many(indexes);
        self
    }

    /// Adds a button that empties the selection. Backspace and Delete do it too while the
    /// list is closed.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the selection as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called with the index of the option the user picked, or `None` when the user
    /// cleared it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with the indexes of every selected option, in the order of the options,
    /// after the user adds, removes or clears.
    pub fn on_change_many(
        mut self,
        handler: impl Fn(&[usize], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change_many = Some(Rc::new(handler));
        self
    }

    /// Text of the selection.
    fn value(&self) -> Option<SharedString> {
        let labels: Vec<_> = self
            .selection
            .indexes()
            .iter()
            .filter_map(|index| self.options.get(*index).cloned())
            .collect();
        match labels.as_slice() {
            [] => None,
            [label] => Some(label.clone()),
            labels => Some(labels.join(", ").into()),
        }
    }

    fn state(&self, window: &mut Window, cx: &mut App) -> Entity<State> {
        window.use_keyed_state((self.id.clone(), "list"), cx, |_, cx| {
            let query = cx.new(|cx| Input::new(self.label.clone(), cx));
            let query_changes = cx.subscribe(&query, |state: &mut State, _, event, cx| {
                if matches!(event, InputChange::Change(_)) {
                    state.active = None;
                    state.scroll.set_offset(Point::default());
                    cx.notify();
                }
            });
            State {
                open: false,
                query,
                active: None,
                scroll: ScrollHandle::new(),
                _query_changes: query_changes,
            }
        })
    }
}

/// Option that matches the search.
#[derive(Clone, Copy)]
struct Match {
    index: usize,
    disabled: bool,
}

/// What the event handlers need, shared by the field and its list.
#[derive(Clone)]
struct Behavior {
    state: Entity<State>,
    field: FocusHandle,
    matches: Rc<[Match]>,
    selection: Selection,
    on_change: Option<ChangeHandler>,
    on_change_many: Option<ManyChangeHandler>,
}

impl Behavior {
    /// Opens the list with a search that starts with `typed`.
    fn open(&self, typed: SharedString, cx: &mut App) {
        let selected = self.selection.indexes().first().copied();
        self.state.update(cx, |state, cx| {
            state.open = true;
            state.scroll = ScrollHandle::new();
            state.active = selected.filter(|_| typed.is_empty());
            if let Some(active) = state.active {
                // The empty search lists every option.
                state.scroll.scroll_to_item(active);
            }
            state
                .query
                .update(cx, |query, cx| query.set_value(typed, cx));
            cx.notify();
        });
    }

    fn close(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open = false;
            cx.notify();
        });
    }

    fn toggle(&self, cx: &mut App) {
        if self.state.read(cx).open {
            self.close(cx);
        } else {
            self.open(SharedString::default(), cx);
        }
    }

    /// Closes the list and moves on from the field.
    fn leave(&self, step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
        self.close(cx);
        window.focus(&self.field, cx);
        presence::step_focus(step, window, cx);
        focus::reveal(window, cx);
    }

    /// Places in the list of the options that can be picked.
    fn enabled(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let matches = self.matches.iter().enumerate();
        matches
            .filter(|(_, option)| !option.disabled)
            .map(|(place, _)| place)
    }

    /// Place in the list of the active option.
    fn active(&self, cx: &App) -> Option<usize> {
        let active = self.state.read(cx).active;
        self.enabled()
            .find(|place| Some(self.matches[*place].index) == active)
            .or_else(|| self.enabled().next())
    }

    fn move_to(&self, place: Option<usize>, cx: &mut App) {
        let Some(place) = place else { return };
        self.state.update(cx, |state, cx| {
            state.active = Some(self.matches[place].index);
            state.scroll.scroll_to_item(place);
            cx.notify();
        });
    }

    fn choose(&self, index: usize, window: &mut Window, cx: &mut App) {
        match &self.selection {
            Selection::One(selected) => {
                self.close(cx);
                if *selected != Some(index) {
                    self.select(Selection::One(Some(index)), window, cx);
                }
            }
            Selection::Many(selected) => {
                self.state.update(cx, |state, _| state.active = Some(index));
                let mut selected = selected.clone();
                match selected.binary_search(&index) {
                    Ok(place) => drop(selected.remove(place)),
                    Err(place) => selected.insert(place, index),
                }
                self.select(Selection::Many(selected), window, cx);
            }
        }
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        let empty = match self.selection {
            Selection::One(_) => Selection::One(None),
            Selection::Many(_) => Selection::Many(Vec::new()),
        };
        self.select(empty, window, cx);
    }

    fn select(&self, selection: Selection, window: &mut Window, cx: &mut App) {
        match selection {
            Selection::One(index) => {
                if let Some(on_change) = &self.on_change {
                    on_change(&index, window, cx);
                }
            }
            Selection::Many(indexes) => {
                if let Some(on_change) = &self.on_change_many {
                    on_change(&indexes, window, cx);
                }
            }
        }
    }

    fn on_field_key(
        &self,
        event: &KeyDownEvent,
        clearable: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        match keystroke.key.as_str() {
            // The key that picked an option may still be down.
            "up" | "down" | "enter" | "space" if event.is_held => {}
            "up" | "down" | "enter" | "space" => self.open(SharedString::default(), cx),
            "backspace" | "delete" if clearable => self.clear(window, cx),
            _ => match &keystroke.key_char {
                Some(typed) if !typed.chars().any(char::is_control) => {
                    self.open(typed.clone().into(), cx);
                }
                _ => return,
            },
        }
        cx.stop_propagation();
    }

    fn on_search_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let active = self.active(cx);
        match keystroke.key.as_str() {
            "up" => {
                let before = self.enabled().rev().find(|place| Some(*place) < active);
                self.move_to(before, cx);
            }
            "down" => {
                let after = self.enabled().find(|place| Some(*place) > active);
                self.move_to(after, cx);
            }
            // The key that opened the list may still be down.
            "enter" if event.is_held => {}
            "enter" => {
                if let Some(place) = active {
                    self.choose(self.matches[place].index, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn option(place: usize, label: SharedString, behavior: &Behavior, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let Match { index, disabled } = behavior.matches[place];
    let is_selected = behavior.selection.contains(index);
    let is_active = behavior.active(cx) == Some(place);
    let hover = behavior.state.clone();
    let choose = behavior.clone();
    div()
        .id(index)
        .role(Role::ListBoxOption)
        .aria_label(label.clone())
        .aria_selected(is_selected)
        .aria_position_in_set(place + 1)
        .aria_size_of_set(behavior.matches.len())
        .when(is_active, |this| this.aria_active_descendant())
        .debug_selector(move || format!("ruxtui-option-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(space::SM)
        .py(space::XS)
        .px(px(6.))
        .rounded(theme.radius_sm())
        .when(is_active, |this| this.bg(theme.colors.muted))
        .map(|this| {
            if disabled {
                return this.opacity(0.5);
            }
            this.cursor_pointer()
                .on_mouse_move(move |_, _, cx| {
                    // Not `move_to`: scrolling under the pointer would reach another option.
                    hover.update(cx, |state, cx| {
                        if state.active != Some(index) {
                            state.active = Some(index);
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, window, cx| choose.choose(index, window, cx))
        })
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(
            div()
                .flex_none()
                .size(rems(1.))
                .when(is_selected, |this| this.child(Icon::new(IconName::Check))),
        )
}

fn list(
    behavior: &Behavior,
    label: SharedString,
    options: &[SharedString],
    empty_message: SharedString,
    cx: &App,
) -> AnyElement {
    let list = div()
        .id("list")
        // The search keeps the focus and the caret.
        .on_any_mouse_down(|_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .cursor_default();
    if behavior.matches.is_empty() {
        return list
            .p(space::SM)
            .text_center()
            .text_color(cx.theme().colors.muted_foreground)
            .debug_selector(|| "ruxtui-combobox-empty".into())
            .child(LiveRegion::new("empty", empty_message))
            .into_any_element();
    }
    list.role(Role::ListBox)
        .aria_label(label)
        .debug_selector(|| "ruxtui-combobox-list".into())
        .flex()
        .flex_col()
        .min_h_0()
        .max_h(px(MAX_LIST_HEIGHT))
        .overflow_y_scroll()
        .track_scroll(&behavior.state.read(cx).scroll)
        .p(space::XS)
        .children((0..behavior.matches.len()).map(|place| {
            option(
                place,
                options[behavior.matches[place].index].clone(),
                behavior,
                cx,
            )
        }))
        .into_any_element()
}

/// Takes the place of the arrow while there is something to clear.
fn clear_button(label: &SharedString, behavior: Behavior, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let hover = if theme.is_dark() {
        colors.muted.opacity(0.5)
    } else {
        colors.muted
    };
    let foreground = colors.foreground;
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(space::XS)
        .flex()
        .items_center()
        .child(
            div()
                .id("clear")
                .role(Role::Button)
                .aria_label(format!("Clear {label}"))
                .debug_selector(|| "ruxtui-combobox-clear".into())
                .flex()
                .items_center()
                .justify_center()
                .size(rems(CLEAR))
                .rounded((theme.radius - px(3.)).max(px(0.)))
                .text_color(colors.muted_foreground)
                .occlude()
                .cursor_pointer()
                .hover(|style| style.bg(hover).text_color(foreground))
                .active(|style| style.top(px(1.)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| {
                    behavior.clear(window, cx);
                    // While the list is open, the focus stays in the search.
                    if !behavior.state.read(cx).open {
                        window.focus(&behavior.field, cx);
                    }
                })
                .child(Icon::new(IconName::X)),
        )
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let state = self.state(window, cx);
        if self.disabled {
            state.update(cx, |state, _| state.open = false);
        }
        let (open, query) = {
            let state = state.read(cx);
            (state.open, state.query.clone())
        };
        let matches: Rc<[Match]> = if open {
            let typed = Query::new(query.read(cx).value());
            (0..self.options.len())
                .filter(|index| typed.matches([self.options[*index].as_ref()]))
                .map(|index| Match {
                    index,
                    disabled: (self.disabled_options)(&index),
                })
                .collect()
        } else {
            Rc::new([])
        };
        let value = self.value();
        let clearable = self.clearable && !self.disabled && value.is_some();
        let behavior = Behavior {
            state,
            field: focus.clone(),
            matches,
            selection: self.selection,
            on_change: self.on_change,
            on_change_many: self.on_change_many,
        };

        let field = PickerField {
            id: &self.id,
            label: self.label.clone(),
            placeholder: self.placeholder,
            value,
            icon: None,
            size: self.size,
            open: Some(open),
            waiting: false,
            content: None,
            place: None,
            disabled: self.disabled,
            invalid: self.invalid,
        }
        .draw(&focus, window, cx)
        .debug_selector(|| "ruxtui-combobox".into())
        .when(!self.disabled, |this| {
            let (keys, click) = (behavior.clone(), behavior.clone());
            this.on_key_down(move |event, window, cx| {
                keys.on_field_key(event, clearable, window, cx);
            })
            .on_click(move |event, _, cx| {
                // Key presses are handled on key down.
                if !matches!(event, ClickEvent::Keyboard(_)) {
                    click.toggle(cx);
                }
            })
        })
        .child(div().flex_none().size(rems(1.)).when(!clearable, |this| {
            let color = cx.theme().colors.muted_foreground;
            this.child(Icon::new(IconName::ChevronDown).color(color))
        }));
        let field = div()
            .relative()
            .w_full()
            .child(field)
            .when(clearable, |this| {
                this.child(clear_button(&self.label, behavior.clone(), cx))
            });

        let popover = Popover::of_field(self.id, self.label.clone(), field.into_any_element())
            .open(open)
            .align(Align::Start)
            .p_0();
        if !open {
            return popover;
        }

        let results = list(
            &behavior,
            self.label.clone(),
            &self.options,
            self.empty_message,
            cx,
        );
        query.update(cx, |query, _| {
            query.label = self.label;
            query.placeholder = self.search_placeholder;
            query.results = Some(results);
        });
        let leave = |step: fn(&mut Window, &mut App)| {
            let behavior = behavior.clone();
            move |window: &mut Window, cx: &mut App| behavior.leave(step, window, cx)
        };
        let (next, previous) = (leave(Window::focus_next), leave(Window::focus_prev));
        let (first, last) = (behavior.clone(), behavior.clone());
        let (keys, close) = (behavior.clone(), behavior);
        popover
            .on_open_change(move |_, _, cx| close.close(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .on_action(move |_: &FocusNext, window, cx| next(window, cx))
                    .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
                    // Before the text field, where these keys move the caret.
                    .capture_action(move |_: &Home, _, cx| {
                        first.move_to(first.enabled().next(), cx);
                        cx.stop_propagation();
                    })
                    .capture_action(move |_: &End, _, cx| {
                        last.move_to(last.enabled().next_back(), cx);
                        cx.stop_propagation();
                    })
                    .on_key_down(move |event, window, cx| keys.on_search_key(event, window, cx))
                    .child(query),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{
        Bounds, Keystroke, Modifiers, Pixels, TestAppContext, VisualTestContext, point, size,
    };

    use super::*;
    use crate::{
        Button, Field, Theme,
        components::testing::{click, draw, press, size_of},
    };

    const FIELD: &str = "ruxtui-combobox";
    const POPUP: &str = "ruxtui-popover";
    const CLEAR_BUTTON: &str = "ruxtui-combobox-clear";
    const CITIES: [&str; 5] = ["Berlin", "Lisbon", "London", "Mumbai", "São Paulo"];

    /// Everything the combobox reported, the last being the selection.
    type Changes = Rc<RefCell<Vec<Vec<usize>>>>;

    fn city() -> Combobox {
        Combobox::new("city", "City")
            .placeholder("Choose a city")
            .options(CITIES)
    }

    /// The combobox, between two buttons for the focus to go to.
    fn show(
        cx: &mut TestAppContext,
        many: bool,
        configure: impl Fn(Combobox) -> Combobox + 'static,
    ) -> (Changes, &mut VisualTestContext) {
        let changes = Changes::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let selected = log.borrow().last().cloned().unwrap_or_default();
            let log = log.clone();
            let combobox = if many {
                city()
                    .selected_many(selected)
                    .on_change_many(move |indexes, window, _| {
                        log.borrow_mut().push(indexes.to_vec());
                        window.refresh();
                    })
            } else {
                city()
                    .selected(selected.first().copied())
                    .on_change(move |index, window, _| {
                        log.borrow_mut().push(index.iter().copied().collect());
                        window.refresh();
                    })
            };
            div()
                .w(px(240.))
                .child(configure(combobox))
                .child(Button::new("after", "After"))
        });
        (changes, cx)
    }

    fn one(cx: &mut TestAppContext) -> (Changes, &mut VisualTestContext) {
        show(cx, false, |combobox| combobox)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds(POPUP).is_some()
    }

    fn shown(cx: &mut VisualTestContext) -> Vec<usize> {
        cx.run_until_parked();
        let selectors = [
            "ruxtui-option-0",
            "ruxtui-option-1",
            "ruxtui-option-2",
            "ruxtui-option-3",
            "ruxtui-option-4",
        ];
        (0..selectors.len())
            .filter(|index| cx.debug_bounds(selectors[*index]).is_some())
            .collect()
    }

    fn announced(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    fn hold(cx: &mut VisualTestContext, key: &'static str) {
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
    }

    #[gpui::test]
    fn has_the_sizes_of_a_select_and_fills_the_width(cx: &mut TestAppContext) {
        for (size, height) in [
            (ControlSize::Sm, 28.),
            (ControlSize::Md, 32.),
            (ControlSize::Lg, 36.),
        ] {
            let (_, cx) = show(cx, false, move |combobox| combobox.size(size));
            assert_eq!(size_of(cx, FIELD), (240., height));
        }
    }

    #[gpui::test]
    fn a_click_opens_and_closes_it(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        assert!(!is_open(cx));
        click(cx, FIELD);
        assert!(is_open(cx));
        let field = cx.debug_bounds(FIELD).unwrap();
        let popup = cx.debug_bounds(POPUP).unwrap();
        assert_eq!(popup.left(), field.left());
        assert_eq!(popup.size.width, field.size.width);
        assert_eq!(popup.top() - field.bottom(), px(4.));
        assert_eq!(size_of(cx, "ruxtui-search"), (230., 32.));
        assert_eq!(size_of(cx, "ruxtui-option-0"), (230., 28.));

        click(cx, "ruxtui-search");
        assert!(is_open(cx));
        click(cx, FIELD);
        assert!(!is_open(cx));

        click(cx, FIELD);
        cx.simulate_click(point(px(700.), px(500.)), Modifiers::default());
        assert!(!is_open(cx));
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn typing_filters_and_enter_picks(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab enter");
        assert_eq!(shown(cx), [0, 1, 2, 3, 4]);
        cx.simulate_input("lon");
        assert_eq!(shown(cx), [2]);
        press(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(*changes.borrow(), [[2]]);

        press(cx, "down");
        assert_eq!(shown(cx), [0, 1, 2, 3, 4], "the search starts empty");
        press(cx, "down enter");
        assert_eq!(changes.borrow()[1..], [[3]], "from the selected option");
    }

    #[gpui::test]
    fn typing_on_the_closed_field_searches(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab s");
        assert!(is_open(cx));
        assert_eq!(shown(cx), [1, 4]);
        cx.simulate_input("ao");
        assert_eq!(shown(cx), [4]);
        press(cx, "enter");
        assert_eq!(*changes.borrow(), [[4]]);

        press(cx, "ctrl-s f5");
        assert!(!is_open(cx), "shortcuts are not text");
    }

    #[gpui::test]
    fn keys_move_through_the_matches(cx: &mut TestAppContext) {
        for (keys, index) in [
            ("tab down enter", 0),
            ("tab down down down enter", 2),
            ("tab down up enter", 0),
            ("tab down down up enter", 0),
            ("tab down end enter", 4),
            ("tab down end down enter", 4),
            ("tab down end up enter", 3),
            ("tab down end home enter", 0),
            ("tab l down enter", 1),
            ("tab l end home enter", 0),
            ("tab l down down down down backspace enter", 0),
        ] {
            let (changes, cx) = one(cx);
            press(cx, keys);
            assert_eq!(*changes.borrow(), [[index]], "{keys}");
        }
    }

    #[gpui::test]
    fn keys_with_modifiers_edit_the_text(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab l o n shift-home backspace");
        assert_eq!(shown(cx), [0, 1, 2, 3, 4]);
        press(cx, "ctrl-enter");
        assert!(is_open(cx));
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn says_when_nothing_matches(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab x y enter down end");
        assert!(is_open(cx));
        assert!(cx.debug_bounds("ruxtui-combobox-empty").is_some());
        assert!(cx.debug_bounds("ruxtui-combobox-list").is_none());
        assert!(announced(cx).contains("\"No results\""));
        assert!(changes.borrow().is_empty());

        click(cx, "ruxtui-combobox-empty");
        press(cx, "backspace backspace");
        assert_eq!(shown(cx), [0, 1, 2, 3, 4], "the search keeps the focus");
    }

    #[gpui::test]
    fn escape_gives_the_focus_back_and_tab_moves_on(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab enter down escape");
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(is_open(cx), "focus is back on the field");

        press(cx, "tab");
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(!is_open(cx), "focus is on the button");
        press(cx, "shift-tab enter");
        assert!(is_open(cx));
        press(cx, "shift-tab");
        assert!(!is_open(cx));
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn the_mouse_picks_and_the_keyboard_goes_on_from_it(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        click(cx, FIELD);
        click(cx, "ruxtui-option-3");
        assert!(!is_open(cx));
        assert_eq!(*changes.borrow(), [[3]]);

        press(cx, "enter");
        let option = cx.debug_bounds("ruxtui-option-1").unwrap();
        cx.simulate_mouse_move(option.center(), None, Modifiers::default());
        press(cx, "down enter");
        assert_eq!(changes.borrow()[1..], [[2]]);
    }

    #[gpui::test]
    fn the_selected_option_closes_it_without_a_change(cx: &mut TestAppContext) {
        let (changes, cx) = show(cx, false, |combobox| combobox.selected(Some(1)));
        press(cx, "tab enter enter");
        assert!(!is_open(cx));
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn a_held_key_neither_picks_nor_opens(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab enter");
        hold(cx, "enter");
        assert!(is_open(cx));
        press(cx, "enter");
        hold(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(changes.borrow().len(), 1);
    }

    #[gpui::test]
    fn several_options_can_be_picked(cx: &mut TestAppContext) {
        let (changes, cx) = show(cx, true, |combobox| combobox);
        press(cx, "tab enter end enter");
        assert!(is_open(cx), "it stays open");
        press(cx, "home enter");
        click(cx, "ruxtui-option-2");
        press(cx, "enter");
        let expected: [&[usize]; 4] = [&[4], &[0, 4], &[0, 2, 4], &[0, 4]];
        assert_eq!(*changes.borrow(), expected);
        assert!(announced(cx).contains("\"Berlin, São Paulo\""));
    }

    #[gpui::test]
    fn disabled_options_are_skipped(cx: &mut TestAppContext) {
        let (changes, cx) = show(cx, false, |combobox| {
            combobox.disabled_options(|index| [0, 2, 4].contains(index))
        });
        press(cx, "tab enter");
        click(cx, "ruxtui-option-2");
        assert!(is_open(cx));
        press(cx, "enter enter down enter enter end up enter");
        assert_eq!(*changes.borrow(), [[1], [3], [1]]);

        press(cx, "b e r enter");
        assert!(is_open(cx), "the only match is disabled");
        assert_eq!(changes.borrow().len(), 3);
    }

    #[gpui::test]
    fn can_be_cleared(cx: &mut TestAppContext) {
        let (changes, cx) = show(cx, false, |combobox| combobox.clearable(true));
        assert!(cx.debug_bounds(CLEAR_BUTTON).is_none(), "nothing to clear");
        press(cx, "tab backspace");
        assert!(changes.borrow().is_empty());

        press(cx, "enter enter");
        click(cx, CLEAR_BUTTON);
        assert!(!is_open(cx));
        assert!(cx.debug_bounds(CLEAR_BUTTON).is_none());
        press(cx, "enter enter delete");
        let expected: [&[usize]; 4] = [&[0], &[], &[0], &[]];
        assert_eq!(*changes.borrow(), expected, "the field has the focus");
    }

    #[gpui::test]
    fn clearing_several_keeps_the_search(cx: &mut TestAppContext) {
        let (changes, cx) = show(cx, true, |combobox| combobox.clearable(true));
        press(cx, "tab enter enter down enter");
        click(cx, CLEAR_BUTTON);
        assert!(is_open(cx));
        assert_eq!(changes.borrow().last(), Some(&vec![]));
        press(cx, "end enter");
        assert_eq!(changes.borrow().last(), Some(&vec![4]));
    }

    #[gpui::test]
    fn is_only_cleared_on_request(cx: &mut TestAppContext) {
        let (changes, cx) = one(cx);
        press(cx, "tab enter enter backspace delete");
        assert!(cx.debug_bounds(CLEAR_BUTTON).is_none());
        assert_eq!(changes.borrow().len(), 1);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (changes, cx) = show(cx, false, |combobox| {
            combobox.selected(Some(0)).clearable(true).disabled(true)
        });
        click(cx, FIELD);
        assert!(!is_open(cx));
        assert!(cx.debug_bounds(CLEAR_BUTTON).is_none());
        press(cx, "tab down backspace");
        assert!(!is_open(cx));
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn screen_readers_follow_the_active_option(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, false, |combobox| {
            combobox.search_placeholder("Search cities").invalid(true)
        });
        let closed = announced(cx);
        for expected in ["\"ComboBox\"", "\"City\"", "\"Choose a city\""] {
            assert!(closed.contains(expected), "{expected} in {closed}");
        }

        press(cx, "tab down down");
        let open = announced(cx);
        for expected in [
            "\"EditableComboBox\"",
            "\"Search cities\"",
            "\"ListBox\"",
            "\"ListBoxOption\"",
        ] {
            assert!(open.contains(expected), "{expected} in {open}");
        }
        let (_, active) = open
            .split_once("\"active_descendant_focus\": ")
            .expect("reported");
        assert!(!active.starts_with("null"), "{open}");
    }

    #[gpui::test]
    fn a_long_list_scrolls_inside_the_window(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            let options = (0..100).map(|n| format!("Option {n}"));
            div().pt(px(200.)).w(px(200.)).child(
                Combobox::new("long", "Long")
                    .options(options)
                    .selected(Some(4)),
            )
        });
        let is_inside = |cx: &mut VisualTestContext, option: Bounds<Pixels>| {
            let list = cx.debug_bounds("ruxtui-combobox-list").unwrap();
            option.top() >= list.top() && option.bottom() <= list.bottom()
        };
        press(cx, "tab enter");
        assert_eq!(size_of(cx, "ruxtui-combobox-list").1, MAX_LIST_HEIGHT);
        press(cx, "end");
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let last = cx.debug_bounds("ruxtui-option-99").unwrap();
        assert!(is_inside(cx, last));
        press(cx, "escape");

        cx.simulate_resize(size(px(400.), px(400.)));
        press(cx, "enter");
        let popup = cx.debug_bounds(POPUP).unwrap();
        let field = cx.debug_bounds(FIELD).unwrap();
        assert!(popup.bottom() <= px(400.));
        assert!(popup.bottom() <= field.top() || popup.top() >= field.bottom());
        assert!(cx.debug_bounds("ruxtui-search").unwrap().size.height == px(32.));
        let list = cx.debug_bounds("ruxtui-combobox-list").unwrap();
        assert!(
            list.bottom() <= popup.bottom(),
            "the list scrolls, not the popup"
        );
        let selected = cx.debug_bounds("ruxtui-option-4").unwrap();
        assert!(is_inside(cx, selected));
    }

    #[gpui::test]
    fn works_in_a_field_in_both_themes_without_handlers(cx: &mut TestAppContext) {
        for theme in [Theme::light(), Theme::dark()] {
            let cx = draw(cx, || {
                Field::new("cities", "Cities")
                    .error(Some("Pick a city"))
                    .child(
                        city()
                            .selected_many([9, 2, 2])
                            .clearable(true)
                            .invalid(true),
                    )
            });
            cx.update(|_, cx| theme.apply(cx));
            press(cx, "tab enter enter");
            assert!(is_open(cx));
            click(cx, CLEAR_BUTTON);
            assert!(
                cx.debug_bounds(CLEAR_BUTTON).is_some(),
                "the caller decides"
            );

            let cx = draw(cx, || city().clearable(true).selected(Some(1)));
            press(cx, "tab backspace enter down enter");
            assert!(!is_open(cx));
        }
    }
}
