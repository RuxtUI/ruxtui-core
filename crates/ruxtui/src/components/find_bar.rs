use std::{ops::Range, rc::Rc};

use gpui::{
    App, ElementId, Entity, IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role,
    SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};

use super::{
    Button, ButtonVariant, IconName, Input, InputGroup, LiveRegion, Toggle, input::Submit,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

/// Direction in which a [`FindBar`] goes through the results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindDirection {
    /// To the result before the current one.
    Previous,
    /// To the result after the current one.
    Next,
}

impl FindDirection {
    /// Index of the result to show, out of `total`. After the last one comes the first.
    /// `None` while there are no results.
    ///
    /// ```
    /// # use ruxtui::FindDirection;
    /// assert_eq!(FindDirection::Next.step(2, 3), Some(0));
    /// ```
    pub fn step(self, current: usize, total: usize) -> Option<usize> {
        let last = total.checked_sub(1)?;
        Some(match self {
            Self::Previous => current.checked_sub(1).unwrap_or(last).min(last),
            Self::Next if current < last => current + 1,
            Self::Next => 0,
        })
    }
}

/// Words of a [`FindBar`]. The default is English.
#[derive(Clone, Debug)]
pub struct FindBarNames {
    /// Name of the bar.
    pub bar: SharedString,
    /// Button that goes to the previous result.
    pub previous: SharedString,
    /// Button that goes to the next result.
    pub next: SharedString,
    /// Button that tells upper and lower case apart.
    pub match_case: SharedString,
    /// Button that closes the bar.
    pub close: SharedString,
    /// Shown when nothing is found.
    pub no_results: SharedString,
    /// Shows the current result, counted from 1, and how many there are.
    pub count: fn(usize, usize) -> String,
}

impl Default for FindBarNames {
    fn default() -> Self {
        Self {
            bar: "Find".into(),
            previous: "Previous result".into(),
            next: "Next result".into(),
            match_case: "Match case".into(),
            close: "Close".into(),
            no_results: "No results".into(),
            count: |current, total| format!("{current} of {total}"),
        }
    }
}

/// Finds `query` in `text` and returns where each result is, in bytes. Results do not
/// overlap. An empty query finds nothing.
///
/// ```
/// # use ruxtui::find_matches;
/// assert_eq!(find_matches("One, two, one", "one", false), [0..3, 10..13]);
/// assert_eq!(find_matches("One, two, one", "one", true), [10..13]);
/// ```
pub fn find_matches(text: &str, query: &str, match_case: bool) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    if match_case {
        let found = text.match_indices(query);
        return found
            .map(|(start, found)| start..start + found.len())
            .collect();
    }
    // Lower case can have another length, so the places come from the original letters.
    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut results = Vec::new();
    let mut rest = 0;
    while let Some(first) = text[rest..].chars().next() {
        match prefix(&text[rest..], &query) {
            Some(length) => {
                results.push(rest..rest + length);
                rest += length;
            }
            None => rest += first.len_utf8(),
        }
    }
    results
}

/// Bytes at the start of `text` that are the same as `query`, which is in lower case.
fn prefix(text: &str, query: &[char]) -> Option<usize> {
    let mut missing = query;
    for (start, letter) in text.char_indices() {
        for letter in letter.to_lowercase() {
            missing = missing.strip_prefix(&[letter])?;
        }
        if missing.is_empty() {
            return Some(start + letter.len_utf8());
        }
    }
    None
}

type MoveHandler = Rc<dyn Fn(&FindDirection, &mut Window, &mut App)>;
type CaseHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;
type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Bar that searches the content of the window, like Ctrl+F in a browser.
///
/// The caller keeps the [`Input`], searches when it changes (see [`find_matches`]) and says
/// which result is the current one. Enter goes to the next result, Shift+Enter to the
/// previous one and Escape closes. Focus the input when you open the bar.
///
/// [`Styled`] methods adjust it, for example `.absolute().top_2().right_2()`.
///
/// ```
/// # use gpui::Entity;
/// # use ruxtui::{FindBar, Input};
/// # fn example(input: Entity<Input>) {
/// FindBar::new("find", input)
///     .results(Some(2), 12)
///     .on_move(|direction, _window, _cx| println!("{direction:?}"))
///     .on_close(|_window, _cx| println!("closed"));
/// # }
/// ```
#[derive(IntoElement)]
pub struct FindBar {
    id: ElementId,
    input: Entity<Input>,
    current: Option<usize>,
    total: usize,
    match_case: bool,
    names: FindBarNames,
    on_move: Option<MoveHandler>,
    on_match_case: Option<CaseHandler>,
    on_close: Option<CloseHandler>,
    style: StyleRefinement,
}

impl FindBar {
    /// Creates a bar around a field, which becomes small. The `id` must be unique in the
    /// window.
    pub fn new(id: impl Into<ElementId>, input: Entity<Input>) -> Self {
        Self {
            id: id.into(),
            input,
            current: None,
            total: 0,
            match_case: false,
            names: FindBarNames::default(),
            on_move: None,
            on_match_case: None,
            on_close: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the index of the current result and how many there are.
    pub fn results(mut self, current: Option<usize>, total: usize) -> Self {
        self.current = current;
        self.total = total;
        self
    }

    /// Changes the words, for other languages.
    pub fn names(mut self, names: FindBarNames) -> Self {
        self.names = names;
        self
    }

    /// Called when the user goes to another result. [`FindDirection::step`] says which.
    pub fn on_move(
        mut self,
        handler: impl Fn(&FindDirection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move = Some(Rc::new(handler));
        self
    }

    /// Adds the button that tells upper and lower case apart, with its current value.
    pub fn match_case(
        mut self,
        match_case: bool,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.match_case = match_case;
        self.on_match_case = Some(Box::new(on_change));
        self
    }

    /// Adds the button that closes the bar. Escape does the same.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl Styled for FindBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for FindBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_empty = self.input.update(cx, |input, _| {
            input.size = ControlSize::Sm;
            input.value().is_empty()
        });
        let theme = cx.theme();
        let colors = &theme.colors;
        let names = self.names;
        let count: SharedString = if is_empty {
            "".into()
        } else if self.total == 0 {
            names.no_results
        } else {
            let current = self.current.map_or(0, |current| current + 1);
            (names.count)(current, self.total).into()
        };
        let can_move = self.total > 0;
        let button = |id: &'static str, label: SharedString, icon| {
            Button::icon_only(id, label, icon)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
        };
        let arrow = |id, label, icon, direction: FindDirection| {
            let on_move = self.on_move.clone();
            button(id, label, icon)
                .disabled(!can_move)
                .on_click(move |_, window, cx| {
                    if let Some(on_move) = &on_move {
                        on_move(&direction, window, cx);
                    }
                })
        };
        let (enter, shift_enter) = (self.on_move.clone(), self.on_move.clone());
        let escape = self.on_close.clone();

        let mut bar = div()
            .id(self.id)
            .role(Role::Search)
            .aria_label(names.bar)
            .flex()
            .items_center()
            .gap(space::XS)
            .p(space::XS)
            .w(px(360.))
            .rounded(theme.radius)
            .border_1()
            .border_color(colors.border)
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .shadow_md();
        bar.style().refine(&self.style);
        bar
            // Before the field, which would send it to the caller as a submit.
            .capture_action(move |_: &Submit, window, cx| {
                cx.stop_propagation();
                if let Some(on_move) = enter.as_ref().filter(|_| can_move) {
                    on_move(&FindDirection::Next, window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let modifiers = event.keystroke.modifiers;
                match event.keystroke.key.as_str() {
                    "escape" if !modifiers.modified() => {
                        let Some(on_close) = &escape else { return };
                        cx.stop_propagation();
                        on_close(window, cx);
                    }
                    "enter" if modifiers.shift && modifiers.number_of_modifiers() == 1 => {
                        cx.stop_propagation();
                        if let Some(on_move) = shift_enter.as_ref().filter(|_| can_move) {
                            on_move(&FindDirection::Previous, window, cx);
                        }
                    }
                    _ => {}
                }
            })
            .child(
                div().flex_1().min_w_0().child(
                    InputGroup::new(self.input)
                        .leading(IconName::Search)
                        .trailing(LiveRegion::new("count", count).into_any_element()),
                ),
            )
            .children(self.on_match_case.map(|on_change| {
                Toggle::icon_only("match-case", names.match_case, IconName::CaseSensitive)
                    .size(ControlSize::Sm)
                    .pressed(self.match_case)
                    .on_change(on_change)
            }))
            .child(arrow(
                "previous",
                names.previous,
                IconName::ChevronUp,
                FindDirection::Previous,
            ))
            .child(arrow(
                "next",
                names.next,
                IconName::ChevronDown,
                FindDirection::Next,
            ))
            .children(self.on_close.map(|on_close| {
                button("close", names.close, IconName::X)
                    .on_click(move |_, window, cx| on_close(window, cx))
            }))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Focusable, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{draw, measure, press};

    type Log = Rc<RefCell<Vec<String>>>;

    fn open(cx: &mut TestAppContext, total: usize) -> (Log, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let input = cx.new(|cx| Input::new("Find", cx).default_value("one"));
        let focus = input.read_with(cx, |input, cx| input.focus_handle(cx));
        let log = Log::default();
        let events = log.clone();
        let cx = draw(cx, move || {
            let write = |log: &Log| {
                let log = log.clone();
                move |text: String| log.borrow_mut().push(text)
            };
            let (moved, case, closed) = (write(&events), write(&events), write(&events));
            FindBar::new("find", input.clone())
                .results((total > 0).then_some(0), total)
                .match_case(false, move |on, _, _| case(format!("case {on}")))
                .on_move(move |direction, _, _| moved(format!("{direction:?}")))
                .on_close(move |_, _| closed("closed".into()))
        });
        cx.update(|window, cx| window.focus(&focus, cx));
        cx.run_until_parked();
        (log, cx)
    }

    #[test]
    fn finds_without_overlap_and_in_any_case() {
        assert_eq!(find_matches("aaaa", "aa", false), [0..2, 2..4]);
        assert_eq!(find_matches("ÁGUA água", "água", false), [0..5, 6..11]);
        assert_eq!(find_matches("İx X", "x", false), [2..3, 4..5]);
        assert_eq!(find_matches("aabab", "ab", false), [1..3, 3..5]);
        assert!(find_matches("text", "", false).is_empty());
        assert!(find_matches("ab", "abc", false).is_empty());
    }

    #[test]
    fn goes_around_the_results() {
        use FindDirection::{Next, Previous};
        assert_eq!(Next.step(0, 3), Some(1));
        assert_eq!(Next.step(2, 3), Some(0));
        assert_eq!(Next.step(9, 3), Some(0));
        assert_eq!(Previous.step(0, 3), Some(2));
        assert_eq!(Previous.step(2, 3), Some(1));
        assert_eq!(Previous.step(9, 3), Some(2));
        assert_eq!(Next.step(0, 0), None);
    }

    #[gpui::test]
    fn the_keyboard_moves_and_closes(cx: &mut TestAppContext) {
        let (log, cx) = open(cx, 3);
        assert_eq!(measure(cx), (360., 38.));
        press(cx, "enter shift-enter escape");
        assert_eq!(*log.borrow(), ["Next", "Previous", "closed"]);
    }

    #[gpui::test]
    fn the_buttons_follow_the_field(cx: &mut TestAppContext) {
        let (log, cx) = open(cx, 3);
        press(cx, "tab space tab space tab space tab space");
        assert_eq!(*log.borrow(), ["case true", "Previous", "Next", "closed"]);
    }

    #[gpui::test]
    fn does_not_move_without_results(cx: &mut TestAppContext) {
        let (log, cx) = open(cx, 0);
        press(cx, "enter shift-enter tab tab space");
        assert_eq!(*log.borrow(), ["closed"]);
    }
}
