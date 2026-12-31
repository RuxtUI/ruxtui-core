use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, Focusable, IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role,
    ScrollHandle, SharedString, Styled, Subscription, Window, div, prelude::*, px,
};

use super::{
    Align, Input, InputChange, Side,
    input::{Submit, Suggestions},
    overlay::{self, Placement},
    search::Query,
    text_editor::TextEditor as _,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space},
};

const MAX_HEIGHT: f32 = 288.;
const MIN_HEIGHT: f32 = 64.;
/// Border of the field, which the list has to skip to line up with it.
const BORDER: f32 = 1.;

type SelectHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

struct State {
    open: bool,
    /// Suggestion the keyboard or the mouse is on. Without one, Enter keeps the text.
    active: Option<usize>,
    /// The text comes from a suggestion, so it does not open the list again.
    picked: bool,
    scroll: ScrollHandle,
    _input_changes: Subscription,
}

/// Text field that suggests how to go on while the user types.
///
/// It adds a list to an [`Input`], which keeps the text: the user can pick a suggestion
/// or write anything else. For a value that has to come from the list, use
/// [`Combobox`](super::Combobox).
///
/// The list opens while the user types and shows the suggestions with every word of the
/// text, whatever the case and the accents. Up and Down move through it, Enter picks and
/// Escape closes it. Down also opens it. Enter without a suggestion submits the field, as
/// usual. Picking one emits [`InputChange::Change`] like typing does.
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::{Autocomplete, Input};
/// # fn example(city: Entity<Input>) {
/// Autocomplete::new(city)
///     .suggestions(["Berlin", "Lisbon", "London"])
///     .on_select(|index, _window, _cx| println!("{index}"));
/// # }
/// ```
#[derive(IntoElement)]
pub struct Autocomplete {
    input: Entity<Input>,
    suggestions: Rc<[SharedString]>,
    filter: bool,
    on_select: Option<SelectHandler>,
}

impl Autocomplete {
    /// Adds suggestions to a field. Create the input once and keep its [`Entity`]. Its
    /// size, label and states apply.
    pub fn new(input: Entity<Input>) -> Self {
        Self {
            input,
            suggestions: Rc::new([]),
            filter: true,
            on_select: None,
        }
    }

    /// Sets the suggestions, in the order they appear.
    pub fn suggestions<T: Into<SharedString>>(
        mut self,
        suggestions: impl IntoIterator<Item = T>,
    ) -> Self {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    /// Whether to leave out the suggestions that do not match the text, which is the
    /// default. Turn it off for a list that already comes from a search.
    pub fn filter(mut self, filter: bool) -> Self {
        self.filter = filter;
        self
    }

    /// Called with the index of the suggestion the user picked, after its text is in the
    /// field.
    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn state(&self, window: &mut Window, cx: &mut App) -> Entity<State> {
        let id = ("ruxtui-autocomplete", self.input.entity_id());
        window.use_keyed_state(id, cx, |_, cx| State {
            open: false,
            active: None,
            picked: false,
            scroll: ScrollHandle::new(),
            _input_changes: cx.subscribe(&self.input, |state: &mut State, _, event, cx| {
                if let InputChange::Change(text) = event {
                    state.open = !std::mem::take(&mut state.picked) && !text.trim().is_empty();
                    state.active = None;
                    state.scroll = ScrollHandle::new();
                    cx.notify();
                }
            }),
        })
    }

    /// Indexes of the suggestions for `text`.
    fn matches(&self, text: &str) -> Vec<usize> {
        let query = Query::new(if self.filter { text } else { "" });
        let matches: Vec<_> = (0..self.suggestions.len())
            .filter(|index| query.matches([self.suggestions[*index].as_ref()]))
            .collect();
        match matches.as_slice() {
            // There is nothing left to suggest.
            [only] if self.suggestions[*only].as_ref() == text => Vec::new(),
            _ => matches,
        }
    }
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    state: Entity<State>,
    input: Entity<Input>,
    suggestions: Rc<[SharedString]>,
    matches: Rc<[usize]>,
    /// Place in `matches` of the active suggestion.
    active: Option<usize>,
    open: bool,
    on_select: Option<SelectHandler>,
}

impl Behavior {
    fn set_open(&self, open: bool, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open = open;
            state.active = None;
            cx.notify();
        });
    }

    fn move_to(&self, place: Option<usize>, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.active = place.map(|place| self.matches[place]);
            if let Some(place) = place {
                state.scroll.scroll_to_item(place);
            }
            cx.notify();
        });
    }

    fn pick(&self, index: usize, window: &mut Window, cx: &mut App) {
        let text = self.suggestions[index].clone();
        let is_new = *self.input.read(cx).value() != text;
        self.state.update(cx, |state, _| state.picked = is_new);
        self.set_open(false, cx);
        self.input.update(cx, |input, cx| {
            let everything = 0..input.buffer().utf16_len();
            input.insert(Some(everything), &text, window, cx);
        });
        if let Some(on_select) = &self.on_select {
            on_select(&index, window, cx);
        }
    }

    fn on_key_down(&self, event: &KeyDownEvent, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        match keystroke.key.as_str() {
            "down" if !self.open => self.set_open(true, cx),
            "down" => {
                let last = self.matches.len() - 1;
                let next = self.active.map_or(0, |place| last.min(place + 1));
                self.move_to(Some(next), cx);
            }
            // Before the first one, the user is back in the text.
            "up" if self.open => {
                self.move_to(self.active.and_then(|place| place.checked_sub(1)), cx);
            }
            "escape" if self.open => self.set_open(false, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn suggestion(place: usize, size: ControlSize, behavior: &Behavior, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let index = behavior.matches[place];
    let label = behavior.suggestions[index].clone();
    let is_active = behavior.active == Some(place);
    let (hover, pick) = (behavior.state.clone(), behavior.clone());
    div()
        .id(index)
        .role(Role::ListBoxOption)
        .aria_label(label.clone())
        .aria_selected(is_active)
        .aria_position_in_set(place + 1)
        .aria_size_of_set(behavior.matches.len())
        .when(is_active, |this| this.aria_active_descendant())
        .debug_selector(move || format!("ruxtui-suggestion-{index}"))
        .flex_none()
        .py(space::XS)
        .px(px(6.))
        .rounded(theme.radius_sm())
        .text_token(size.text())
        .truncate()
        .when(is_active, |this| this.bg(theme.colors.muted))
        .cursor_pointer()
        .on_mouse_move(move |_, _, cx| {
            // Not `move_to`: scrolling under the pointer would reach another one.
            hover.update(cx, |state, cx| {
                if state.active != Some(index) {
                    state.active = Some(index);
                    cx.notify();
                }
            });
        })
        .on_click(move |_, window, cx| pick.pick(index, window, cx))
        .child(label)
}

impl RenderOnce for Autocomplete {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state(window, cx);
        let (text, disabled, size, label) = {
            let input = self.input.read(cx);
            let label = input.label.clone();
            (input.value().clone(), input.disabled, input.size, label)
        };
        let is_focused = !disabled && self.input.focus_handle(cx).is_focused(window);
        if !is_focused {
            state.update(cx, |state, _| state.open = false);
        }
        let matches: Rc<[usize]> = if state.read(cx).open {
            self.matches(&text).into()
        } else {
            Rc::new([])
        };
        let behavior = {
            let state_now = state.read(cx);
            Behavior {
                active: matches
                    .iter()
                    .position(|index| Some(*index) == state_now.active),
                open: !matches.is_empty(),
                state: state.clone(),
                input: self.input.clone(),
                suggestions: self.suggestions,
                matches,
                on_select: self.on_select,
            }
        };

        let id = ("ruxtui-autocomplete", self.input.entity_id()).into();
        let bounds = overlay::trigger_bounds(&id, window, cx);
        let list: Option<AnyElement> = behavior.open.then(|| {
            let placement = Placement::new(Side::Bottom, Align::Start);
            let room = placement.room(bounds, window.viewport_size().height);
            let content = overlay::surface(cx)
                .id("suggestions")
                .role(Role::ListBox)
                .aria_label(label)
                .debug_selector(|| "ruxtui-suggestions".into())
                // The field keeps the focus and the caret.
                .on_any_mouse_down(|_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .cursor_default()
                .w(bounds.size.width)
                .max_h(room.min(px(MAX_HEIGHT)).max(px(MIN_HEIGHT)))
                .overflow_y_scroll()
                .track_scroll(&state.read(cx).scroll)
                .p(space::XS)
                .children(
                    (0..behavior.matches.len()).map(|place| suggestion(place, size, &behavior, cx)),
                );
            let close = behavior.clone();
            div()
                .absolute()
                .top(px(-BORDER))
                .left(px(-BORDER))
                .child(overlay::popup(
                    bounds,
                    placement,
                    move |_, cx| close.set_open(false, cx),
                    content,
                ))
                .into_any_element()
        });
        self.input.update(cx, |input, _| {
            input.suggestions = Some(Suggestions { list })
        });

        let (wrapper, _) = overlay::trigger(&id, [self.input.into_any_element()], window, cx);
        wrapper.w_full().when(!disabled, |this| {
            let (enter, keys) = (behavior.clone(), behavior);
            // Before the field, where Enter submits.
            this.capture_action(move |_: &Submit, window, cx| {
                if let Some(place) = enter.active {
                    enter.pick(enter.matches[place], window, cx);
                    cx.stop_propagation();
                }
            })
            .on_key_down(move |event, _, cx| keys.on_key_down(event, cx))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press},
    };

    const LIST: &str = "ruxtui-suggestions";
    const CITIES: [&str; 5] = ["Berlin", "Lisbon", "London", "Mumbai", "São Paulo"];

    #[derive(Default)]
    struct Log {
        picked: Vec<usize>,
        events: Vec<InputChange>,
    }

    fn show(
        cx: &mut TestAppContext,
        configure: impl Fn(Autocomplete) -> Autocomplete + 'static,
    ) -> (Entity<Input>, Rc<RefCell<Log>>, &mut VisualTestContext) {
        let input = cx.new(|cx| Input::new("City", cx));
        let log = Rc::<RefCell<Log>>::default();
        let (field, events, picked) = (input.clone(), log.clone(), log.clone());
        cx.update(|cx| {
            cx.subscribe(&input, move |_, event, _| {
                events.borrow_mut().events.push(event.clone());
            })
            .detach();
        });
        let cx = draw(cx, move || {
            let picked = picked.clone();
            div()
                .w(px(240.))
                .child(configure(
                    Autocomplete::new(field.clone())
                        .suggestions(CITIES)
                        .on_select(move |index, _, _| picked.borrow_mut().picked.push(*index)),
                ))
                .child(Button::new("after", "After"))
        });
        press(cx, "tab");
        (input, log, cx)
    }

    fn shown(cx: &mut VisualTestContext) -> Vec<usize> {
        cx.run_until_parked();
        let selectors = [
            "ruxtui-suggestion-0",
            "ruxtui-suggestion-1",
            "ruxtui-suggestion-2",
            "ruxtui-suggestion-3",
            "ruxtui-suggestion-4",
        ];
        (0..selectors.len())
            .filter(|index| cx.debug_bounds(selectors[*index]).is_some())
            .collect()
    }

    fn text(input: &Entity<Input>, cx: &mut VisualTestContext) -> String {
        input.read_with(cx, |input, _| input.value().to_string())
    }

    #[gpui::test]
    fn typing_narrows_the_list_and_enter_picks(cx: &mut TestAppContext) {
        let (input, log, cx) = show(cx, |field| field);
        assert!(shown(cx).is_empty(), "closed until the user types");
        cx.simulate_input("lON");
        assert_eq!(shown(cx), [2]);
        press(cx, "backspace");
        assert_eq!(shown(cx), [2, 4]);
        press(cx, "backspace");
        assert_eq!(shown(cx), [0, 1, 2, 4]);
        press(cx, "down down enter");
        assert_eq!(text(&input, cx), "Lisbon");
        assert!(shown(cx).is_empty(), "picking closes the list");
        assert_eq!(log.borrow().picked, [1]);
        assert_eq!(
            log.borrow().events.last(),
            Some(&InputChange::Change("Lisbon".into()))
        );
        press(cx, "backspace");
        assert_eq!(shown(cx), [1], "typing opens it again");
    }

    #[gpui::test]
    fn picking_the_text_that_is_there_does_not_block_the_next_change(cx: &mut TestAppContext) {
        let (input, _, cx) = show(cx, |field| field.filter(false));
        cx.simulate_input("Berlin");
        press(cx, "down enter");
        assert_eq!(text(&input, cx), "Berlin");
        press(cx, "backspace");
        assert_eq!(shown(cx), [0, 1, 2, 3, 4]);
    }

    #[gpui::test]
    fn free_text_is_submitted(cx: &mut TestAppContext) {
        let (input, log, cx) = show(cx, |field| field);
        cx.simulate_input("l");
        press(cx, "down up enter");
        assert_eq!(text(&input, cx), "l");
        assert!(log.borrow().picked.is_empty());
        assert_eq!(log.borrow().events.last(), Some(&InputChange::Submit));
    }

    #[gpui::test]
    fn the_keys_open_and_close_the_list(cx: &mut TestAppContext) {
        let (_, _, cx) = show(cx, |field| field);
        press(cx, "up");
        assert!(shown(cx).is_empty());
        press(cx, "down");
        assert_eq!(shown(cx), [0, 1, 2, 3, 4]);
        press(cx, "escape");
        assert!(shown(cx).is_empty());
        press(cx, "down tab");
        assert!(shown(cx).is_empty(), "it closes when the focus leaves");
        press(cx, "shift-tab");
        assert!(shown(cx).is_empty());
    }

    #[gpui::test]
    fn the_mouse_picks_and_keeps_the_focus_in_the_field(cx: &mut TestAppContext) {
        let (input, log, cx) = show(cx, |field| field);
        press(cx, "down");
        click(cx, "ruxtui-suggestion-3");
        assert_eq!(text(&input, cx), "Mumbai");
        assert_eq!(log.borrow().picked, [3]);
        assert!(cx.update(|window, cx| input.focus_handle(cx).is_focused(window)));
        press(cx, "backspace");
        assert_eq!(text(&input, cx), "Mumba", "the caret is at the end");
        cx.simulate_click(point(px(600.), px(600.)), Modifiers::default());
        assert!(shown(cx).is_empty());
    }

    #[gpui::test]
    fn the_list_lines_up_with_the_field(cx: &mut TestAppContext) {
        let (_, _, cx) = show(cx, |field| field);
        press(cx, "down");
        press(cx, "down");
        let list = cx.debug_bounds(LIST).expect("open");
        let subject = cx.debug_bounds("subject").unwrap();
        assert_eq!(list.left(), subject.left());
        assert_eq!(list.size.width, px(240.));
        assert_eq!(list.top(), subject.top() + px(32. + 4.));
    }

    #[gpui::test]
    fn nothing_to_suggest_shows_no_list(cx: &mut TestAppContext) {
        let (_, _, cx) = show(cx, |field| field);
        cx.simulate_input("xyz");
        assert!(cx.debug_bounds(LIST).is_none());
        press(cx, "down down up enter");
        assert!(cx.debug_bounds(LIST).is_none());
        press(cx, "backspace backspace backspace");
        cx.simulate_input("Berlin");
        cx.run_until_parked();
        assert!(cx.debug_bounds(LIST).is_none(), "the text is complete");
    }

    #[gpui::test]
    fn a_disabled_field_never_opens(cx: &mut TestAppContext) {
        let (input, _, cx) = show(cx, |field| field);
        press(cx, "down");
        input.update(cx, |input, cx| input.set_disabled(true, cx));
        assert!(shown(cx).is_empty());
        press(cx, "down");
        assert!(shown(cx).is_empty());
    }

    #[gpui::test]
    fn screen_readers_hear_the_active_suggestion(cx: &mut TestAppContext) {
        let (_, _, cx) = show(cx, |field| field);
        let announced = |cx: &mut VisualTestContext| {
            cx.simulate_accessibility_activation();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            cx.update(|window, _| window.debug_a11y_tree_json())
                .expect("accessibility is on")
        };
        assert!(announced(cx).contains("\"EditableComboBox\""));
        press(cx, "down down");
        let open = announced(cx);
        for expected in ["\"ListBox\"", "\"ListBoxOption\"", "\"Berlin\""] {
            assert!(open.contains(expected), "{expected} in {open}");
        }
        assert!(open.contains("\"active_descendant_focus\": "), "{open}");
    }
}
