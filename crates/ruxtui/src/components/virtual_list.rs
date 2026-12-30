use std::rc::Rc;

use gpui::{
    AbsoluteLength, AnyElement, App, Div, ElementId, FocusHandle, IntoElement, KeyDownEvent,
    ListSizingBehavior, ParentElement, Pixels, RenderOnce, Role, ScrollStrategy, SharedString,
    Stateful, StyleRefinement, Styled, UniformListScrollHandle, Window, div, prelude::*, px,
    uniform_list,
};

use super::{ScrollAxes, focus, scroll_area::Scrolling};
use crate::{ActiveTheme, tokens::space};

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type RowBuilder = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;
type RowLabel = Rc<dyn Fn(usize, &App) -> SharedString>;

/// Lets the caller scroll a [`VirtualList`].
///
/// Keep it in your view, pass it to [`VirtualList::scroll_handle`] on every render
/// and call [`scroll_to`](Self::scroll_to).
#[derive(Clone, Debug, Default)]
pub struct VirtualListHandle(UniformListScrollHandle);

impl VirtualListHandle {
    /// Creates a handle for one list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the row at `index`. A row that is out of view goes to the middle, and
    /// one that is already visible stays where it is.
    pub fn scroll_to(&self, index: usize, window: &mut Window) {
        self.0.scroll_to_item(index, ScrollStrategy::Center);
        window.refresh();
    }
}

/// List that only draws the rows on screen, for thousands of rows of the same height.
///
/// Every row is as tall as the first one. Give the list a height with the [`Styled`]
/// methods, for example `.h(px(280.))`, `.max_h(px(280.))` or `.flex_1()`. Without
/// one it is as tall as all its rows, and draws all of them.
///
/// With [`on_change`](Self::on_change) it is a list box, controlled like
/// [`Select`](super::Select): the caller keeps the index of the selected row. It is
/// one stop for Tab. Up, Down, Home, End, Page Up and Page Down select a row and
/// scroll to it, Enter or a double click activate it. Without `on_change` it is a
/// plain list that only scrolls, with the same keys.
///
/// Screen readers do not get text from the content of a row, so name each one with
/// [`row_label`](Self::row_label).
///
/// ```
/// # use gpui::{Styled, px};
/// # use ruxtui::VirtualList;
/// VirtualList::new("files", "Files", 10_000, |index, _window, _cx| {
///     format!("File {index}")
/// })
/// .row_label(|index, _cx| format!("File {index}"))
/// .selected(Some(0))
/// .on_change(|index, _window, _cx| println!("{index}"))
/// .h(px(280.));
/// ```
#[derive(IntoElement)]
pub struct VirtualList {
    id: ElementId,
    label: SharedString,
    count: usize,
    render_row: RowBuilder,
    row_label: Option<RowLabel>,
    selected: Option<usize>,
    on_change: Option<ChangeHandler>,
    on_activate: Option<ChangeHandler>,
    handle: Option<VirtualListHandle>,
    style: StyleRefinement,
}

impl VirtualList {
    /// Creates a list of `count` rows. `render_row` builds the content of the row at
    /// an index, only when it is needed. Screen readers announce `label`. The `id`
    /// must be unique in the window.
    pub fn new<R: IntoElement>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        count: usize,
        render_row: impl Fn(usize, &mut Window, &mut App) -> R + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count,
            render_row: Rc::new(move |index, window, cx| {
                render_row(index, window, cx).into_any_element()
            }),
            row_label: None,
            selected: None,
            on_change: None,
            on_activate: None,
            handle: None,
            style: StyleRefinement::default(),
        }
    }

    /// Name that screen readers announce for the row at an index.
    pub fn row_label<T: Into<SharedString>>(
        mut self,
        label: impl Fn(usize, &App) -> T + 'static,
    ) -> Self {
        self.row_label = Some(Rc::new(move |index, cx| label(index, cx).into()));
        self
    }

    /// Sets the index of the selected row. An index past the last row selects nothing.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Makes the rows selectable. Called with the index of the row the user selected.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with the index of the row the user opened, with Enter on the selected
    /// row or a double click. Only a list with [`on_change`](Self::on_change) has it.
    pub fn on_activate(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }

    /// Lets the caller scroll the list.
    pub fn scroll_handle(mut self, handle: &VirtualListHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
}

impl Styled for VirtualList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Rows that are only built while on screen, with the scrolling of a
/// [`ScrollArea`](super::ScrollArea). The components built on rows share it.
#[derive(Clone)]
pub(super) struct Viewport {
    rows: UniformListScrollHandle,
    pub(super) scrolling: Scrolling,
}

impl Viewport {
    pub(super) fn new(
        id: &ElementId,
        handle: Option<&VirtualListHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let rows = match handle {
            Some(handle) => handle.0.clone(),
            None => window
                .use_keyed_state((id.clone(), "rows"), cx, |_, _| {
                    UniformListScrollHandle::new()
                })
                .read(cx)
                .clone(),
        };
        let scrolling = Scrolling::new(id, ScrollAxes::Vertical, window, cx);
        let base = rows.0.borrow().base_handle.clone();
        scrolling.follow(&base, cx);
        Self { rows, scrolling }
    }

    /// Scrolls as little as possible to show the row.
    pub(super) fn reveal(&self, index: usize, window: &mut Window) {
        self.rows.scroll_to_item(index, ScrollStrategy::Nearest);
        window.refresh();
    }

    /// Rows that fit in the view, at least one.
    pub(super) fn page(&self, count: usize) -> usize {
        let Some(size) = self.rows.0.borrow().last_item_size else {
            return 1;
        };
        let row = size.contents.height / count.max(1) as f32;
        if row <= Pixels::ZERO {
            return 1;
        }
        // Layout rounds to the device pixel, which must not cost a row.
        ((size.item.height / row + 0.01) as usize).max(1)
    }

    /// Puts the rows and the scrollbar inside `container`, which `focus` belongs to.
    pub(super) fn fill(
        &self,
        container: Stateful<Div>,
        count: usize,
        row: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
        focus: &FocusHandle,
    ) -> Stateful<Div> {
        let rows = uniform_list("rows", count, move |range, window, cx| {
            range.map(|index| row(index, window, cx)).collect()
        })
        .with_sizing_behavior(ListSizingBehavior::Infer)
        .track_scroll(&self.rows)
        .flex_auto()
        .min_h_0()
        .w_full();
        let wheel = self.scrolling.clone();
        container
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            // Runs after the rows have moved, because it is behind them.
            .on_scroll(move |_, _, cx| wheel.after_wheel(cx))
            .child(rows)
            .child(self.scrolling.bars(focus))
    }
}

/// Row that a key moves the selection to, or `None` if the key does not move it.
pub(super) fn destination(
    key: &str,
    selected: Option<usize>,
    count: usize,
    page: usize,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let target = match (key, selected) {
        ("end", _) => last,
        ("home", _) => 0,
        ("up" | "down" | "pageup" | "pagedown", None) => 0,
        ("up", Some(index)) => index.saturating_sub(1),
        ("down", Some(index)) => index + 1,
        ("pageup", Some(index)) => index.saturating_sub(page),
        ("pagedown", Some(index)) => index.saturating_add(page),
        _ => return None,
    };
    Some(target.min(last))
}

/// What the rows and the event handlers need.
#[derive(Clone)]
struct Behavior {
    count: usize,
    selected: Option<usize>,
    on_change: Option<ChangeHandler>,
    on_activate: Option<ChangeHandler>,
    viewport: Viewport,
}

impl Behavior {
    fn selectable(&self) -> bool {
        self.on_change.is_some()
    }

    fn select(&self, index: usize, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_change
            && self.selected != Some(index)
        {
            on_change(&index, window, cx);
        }
    }

    fn activate(&self, index: usize, window: &mut Window, cx: &mut App) {
        if self.selectable()
            && let Some(on_activate) = &self.on_activate
        {
            on_activate(&index, window, cx);
        }
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        if !self.selectable() {
            return self.viewport.scrolling.on_key_down(event, cx);
        }
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let key = keystroke.key.as_str();
        let page = self.viewport.page(self.count);
        if let Some(index) = destination(key, self.selected, self.count, page) {
            self.viewport.reveal(index, window);
            self.select(index, window, cx);
        } else if self.on_activate.is_some()
            && let ("enter", Some(index)) = (key, self.selected)
        {
            if !event.is_held {
                self.activate(index, window, cx);
            }
        } else {
            return;
        }
        cx.stop_propagation();
    }
}

fn row(
    index: usize,
    content: AnyElement,
    label: Option<SharedString>,
    behavior: &Behavior,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let selectable = behavior.selectable();
    let selected = selectable && behavior.selected == Some(index);
    let hover = theme.colors.muted.opacity(0.5);
    let click = behavior.clone();
    div()
        .id(index)
        .role(if selectable {
            Role::ListBoxOption
        } else {
            Role::ListItem
        })
        .when_some(label, |this, label| this.aria_label(label))
        .aria_position_in_set(index + 1)
        .aria_size_of_set(behavior.count)
        .debug_selector(move || format!("ruxtui-row-{index}"))
        .flex()
        .items_center()
        .w_full()
        .py(space::XS)
        .px(px(6.))
        .rounded(theme.radius_sm())
        .when(selectable, |this| {
            this.aria_selected(selected)
                .cursor_pointer()
                .map(|this| {
                    if selected {
                        this.bg(theme.colors.muted).aria_active_descendant()
                    } else {
                        this.hover(move |style| style.bg(hover))
                    }
                })
                .on_click(move |event, window, cx| {
                    click.select(index, window, cx);
                    if event.click_count() == 2 {
                        click.activate(index, window, cx);
                    }
                })
        })
        .child(div().flex_1().min_w_0().child(content))
}

impl RenderOnce for VirtualList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let viewport = Viewport::new(&self.id, self.handle.as_ref(), window, cx);
        let behavior = Behavior {
            count: self.count,
            selected: self.selected.filter(|index| *index < self.count),
            on_change: self.on_change,
            on_activate: self.on_activate,
            viewport: viewport.clone(),
        };
        let selectable = behavior.selectable();
        let stop = if selectable {
            self.count > 0
        } else {
            viewport.scrolling.overflows(cx)
        };
        let focus = focus::handle(&self.id, window, cx).tab_stop(stop);
        let focus_visible = stop && focus::is_visible(&focus, window);
        let ring = cx.theme().colors.ring.opacity(0.5);
        let radius = self
            .style
            .corner_radii
            .top_left
            .map_or(Pixels::ZERO, |radius: AbsoluteLength| {
                radius.to_pixels(window.rem_size())
            });

        let mut list = div()
            .id(self.id)
            .role(if selectable {
                Role::ListBox
            } else {
                Role::List
            })
            .aria_label(self.label);
        list.style().refine(&self.style);
        let keys = behavior.clone();
        let (render_row, row_label) = (self.render_row, self.row_label);
        let build = move |index, window: &mut Window, cx: &mut App| {
            let content = render_row(index, window, cx);
            let label = row_label.as_ref().map(|label| label(index, cx));
            row(index, content, label, &behavior, cx).into_any_element()
        };
        viewport
            .fill(list, self.count, build, &focus)
            .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
            // After the scrollbar, which would take its own request to be shown.
            .map(|this| focus::track(this, &focus, cx))
            .when(focus_visible, |this| this.child(focus::ring(ring, radius)))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeSet,
    };

    use gpui::{
        Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ScrollDelta, ScrollEvent,
        TestAppContext, VisualTestContext, point,
    };

    use super::*;
    use crate::{
        Button, ScrollArea,
        components::testing::{click, draw, measure, press, size_of},
    };

    /// Ten rows of 28px.
    const HEIGHT: f32 = 280.;

    #[derive(Clone)]
    struct Probe {
        count: Rc<Cell<usize>>,
        selected: Rc<Cell<Option<usize>>>,
        changes: Rc<RefCell<Vec<usize>>>,
        activated: Rc<RefCell<Vec<usize>>>,
        /// Rows built since the last [`Probe::built`].
        built: Rc<RefCell<BTreeSet<usize>>>,
        handle: VirtualListHandle,
    }

    impl Probe {
        fn new(count: usize) -> Self {
            Self {
                count: Rc::new(Cell::new(count)),
                selected: Rc::default(),
                changes: Rc::default(),
                activated: Rc::default(),
                built: Rc::default(),
                handle: VirtualListHandle::new(),
            }
        }

        fn list(&self) -> VirtualList {
            let probe = self.clone();
            let built = self.built.clone();
            let activated = self.activated.clone();
            VirtualList::new("list", "Files", self.count.get(), move |index, _, _| {
                built.borrow_mut().insert(index);
                format!("File {index}")
            })
            .row_label(|index, _| format!("File {index}"))
            .selected(self.selected.get())
            .on_change(move |index, window, _| {
                probe.selected.set(Some(*index));
                probe.changes.borrow_mut().push(*index);
                window.refresh();
            })
            .on_activate(move |index, _, _| activated.borrow_mut().push(*index))
            .scroll_handle(&self.handle)
            .w(px(200.))
            .h(px(HEIGHT))
        }

        fn open<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            let probe = self.clone();
            draw(cx, move || {
                div().child(probe.list()).child(Button::new("next", "Next"))
            })
        }

        /// Rows built by one frame.
        fn built(&self, cx: &mut VisualTestContext) -> BTreeSet<usize> {
            self.built.borrow_mut().clear();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            self.built.borrow().clone()
        }

        fn selected_after(&self, cx: &mut VisualTestContext, keys: &'static str) -> usize {
            press(cx, keys);
            self.selected.get().expect("a selected row")
        }
    }

    /// First and last row on screen, with rows aligned to the top of the view. The
    /// first row is also built to measure all of them, so it is an extra one.
    fn visible(cx: &mut VisualTestContext, probe: &Probe) -> (usize, usize) {
        let mut built = probe.built(cx);
        if built.len() > 10 {
            built.remove(&0);
        }
        (*built.first().unwrap(), *built.last().unwrap())
    }

    fn wheel(cx: &mut VisualTestContext, y: f32) {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..Default::default()
        });
    }

    fn accessibility_tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn only_builds_the_rows_on_screen(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        assert_eq!(size_of(cx, "ruxtui-row-0"), (200., 28.));
        assert_eq!(probe.built(cx), (0..10).collect());
        wheel(cx, -28. * 500.);
        assert_eq!(visible(cx, &probe), (500, 509));
        assert_eq!(probe.built(cx).len(), 11, "and the one that is measured");
        assert!(cx.debug_bounds("ruxtui-row-499").is_none());
    }

    #[gpui::test]
    fn keys_move_the_selection_and_show_it(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        press(cx, "tab");
        for (key, expected, first) in [
            ("down", 0, 0),
            ("down", 1, 0),
            ("up", 0, 0),
            ("pagedown", 10, 1),
            ("pagedown", 20, 11),
            ("pageup", 10, 10),
            ("end", 9999, 9990),
            ("pageup", 9989, 9989),
            ("home", 0, 0),
        ] {
            assert_eq!(probe.selected_after(cx, key), expected, "{key}");
            assert_eq!(visible(cx, &probe).0, first, "{key}");
        }
        probe.changes.borrow_mut().clear();
        press(cx, "up home a ctrl-down escape");
        assert!(probe.changes.borrow().is_empty());
    }

    #[gpui::test]
    fn a_key_comes_back_to_a_selection_out_of_view(cx: &mut TestAppContext) {
        let probe = Probe::new(100);
        probe.selected.set(Some(99));
        let cx = probe.open(cx);
        assert_eq!(visible(cx, &probe).0, 0);
        press(cx, "tab down");
        assert_eq!(visible(cx, &probe), (90, 99));
        assert!(probe.changes.borrow().is_empty(), "already the last");
    }

    #[gpui::test]
    fn enter_activates_the_selected_row(cx: &mut TestAppContext) {
        let probe = Probe::new(5);
        let cx = probe.open(cx);
        press(cx, "tab enter");
        assert!(probe.activated.borrow().is_empty(), "nothing selected");
        press(cx, "end enter");
        assert_eq!(*probe.activated.borrow(), [4]);
    }

    #[gpui::test]
    fn a_click_selects_and_a_double_click_activates(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        click(cx, "ruxtui-row-3");
        click(cx, "ruxtui-row-3");
        assert_eq!(*probe.changes.borrow(), [3]);
        assert!(probe.activated.borrow().is_empty());
        let position = cx.debug_bounds("ruxtui-row-5").unwrap().center();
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
        assert_eq!(*probe.changes.borrow(), [3, 5]);
        assert_eq!(*probe.activated.borrow(), [5]);
        assert_eq!(probe.selected_after(cx, "down"), 6, "the click took focus");
    }

    #[gpui::test]
    fn the_list_is_one_stop_for_tab(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        press(cx, "tab down tab down");
        assert_eq!(*probe.changes.borrow(), [0]);
        press(cx, "shift-tab down");
        assert_eq!(*probe.changes.borrow(), [0, 1]);
    }

    #[gpui::test]
    fn the_scrollbar_moves_the_rows(cx: &mut TestAppContext) {
        let probe = Probe::new(100);
        let cx = probe.open(cx);
        cx.simulate_click(point(px(195.), px(HEIGHT - 5.)), Modifiers::default());
        assert!(visible(cx, &probe).0 >= 8, "a page down");
    }

    #[gpui::test]
    fn the_caller_scrolls_to_a_row(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        let handle = probe.handle.clone();
        cx.update(|window, _| handle.scroll_to(5_000, window));
        let (first, last) = visible(cx, &probe);
        assert!(first < 5_000 && 5_000 < last, "{first}..{last}");
        cx.update(|window, _| handle.scroll_to(first + 1, window));
        assert_eq!(visible(cx, &probe).0, first, "already visible");
        cx.update(|window, _| handle.scroll_to(usize::MAX / 2, window));
        assert_eq!(visible(cx, &probe).1, 9_999);
    }

    #[gpui::test]
    fn an_empty_list_takes_no_focus(cx: &mut TestAppContext) {
        let probe = Probe::new(0);
        probe.selected.set(Some(0));
        let cx = probe.open(cx);
        assert_eq!(probe.built(cx), BTreeSet::new());
        press(cx, "tab down end enter");
        assert!(probe.changes.borrow().is_empty());
        assert!(probe.activated.borrow().is_empty());
        let handle = probe.handle.clone();
        cx.update(|window, _| handle.scroll_to(3, window));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_count_that_shrinks_below_the_selection(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        press(cx, "tab end");
        probe.count.set(3);
        assert_eq!(probe.built(cx), (0..3).collect());
        let top = |cx: &mut VisualTestContext| cx.debug_bounds("ruxtui-row-0").unwrap().top();
        assert_eq!(top(cx), px(0.));
        let tree = accessibility_tree(cx);
        assert!(!tree.contains("\"selected\": true"), "{tree}");
        press(cx, "enter");
        assert!(probe.activated.borrow().is_empty());
        assert_eq!(probe.selected_after(cx, "down"), 0);
    }

    #[gpui::test]
    fn screen_readers_get_a_list_box_with_the_size_of_the_set(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        probe.selected.set(Some(2));
        let cx = probe.open(cx);
        press(cx, "tab");
        let tree = accessibility_tree(cx);
        for expected in [
            "\"ListBox\"",
            "\"ListBoxOption\"",
            "\"size_of_set\": 10000",
            "\"position_in_set\": 3",
            "\"selected\": true",
            "\"File 2\"",
        ] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "{tree}"
        );
    }

    /// A list without selection, over `count` rows.
    fn plain(cx: &mut TestAppContext, count: usize) -> &mut VisualTestContext {
        draw(cx, move || {
            VirtualList::new("log", "Log", count, |index, _, _| format!("Line {index}"))
                .selected(Some(0))
                .on_activate(|_, _, _| panic!("a plain list has nothing to activate"))
                .w(px(200.))
                .max_h(px(HEIGHT))
        })
    }

    #[gpui::test]
    fn a_plain_list_only_scrolls(cx: &mut TestAppContext) {
        let cx = plain(cx, 100);
        assert_eq!(measure(cx), (200., HEIGHT));
        press(cx, "tab down down enter");
        let top = cx.debug_bounds("ruxtui-row-2").unwrap().top();
        assert_eq!(top, px(2. * 28. - 2. * 40.));
        press(cx, "end");
        click(cx, "ruxtui-row-99");
        let tree = accessibility_tree(cx);
        for expected in ["\"List\"", "\"ListItem\""] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(!tree.contains("ListBox"), "{tree}");
    }

    #[gpui::test]
    fn grows_up_to_its_largest_height(cx: &mut TestAppContext) {
        let cx = plain(cx, 3);
        assert_eq!(measure(cx), (200., 3. * 28.));
        cx.update(|window, cx| {
            window.focus_next(cx);
            assert!(window.focused(cx).is_none(), "everything fits");
        });
    }

    #[gpui::test]
    fn the_wheel_moves_on_to_an_outer_area_at_the_end(cx: &mut TestAppContext) {
        let probe = Probe::new(20);
        let inner = probe.clone();
        let cx = draw(cx, move || {
            ScrollArea::new("outer", "Outer")
                .h(px(HEIGHT))
                .child(inner.list())
                .child(div().h(px(100.)))
        });
        let top = |cx: &mut VisualTestContext| cx.debug_bounds("subject").unwrap().top();
        let start = top(cx);
        wheel(cx, -100.);
        assert_eq!(visible(cx, &probe).0, 3);
        wheel(cx, -1000.);
        wheel(cx, -50.);
        assert_eq!(start, top(cx));
        assert_eq!(visible(cx, &probe).1, 19);
    }

    #[test]
    fn a_key_stays_inside_the_list() {
        assert_eq!(destination("down", Some(2), 3, 10), Some(2));
        assert_eq!(destination("pagedown", Some(1), 3, 10), Some(2));
        assert_eq!(destination("pageup", Some(1), 3, 10), Some(0));
        assert_eq!(destination("pagedown", None, 3, 10), Some(0));
        assert_eq!(destination("end", None, 3, 10), Some(2));
        assert_eq!(destination("end", None, 0, 10), None);
        assert_eq!(destination("left", Some(1), 3, 10), None);
    }
}
