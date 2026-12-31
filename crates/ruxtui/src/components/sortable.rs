use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, EntityId, FocusHandle, IntoElement, KeyDownEvent,
    ParentElement, Pixels, Point, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window,
    div, prelude::*, px, rems,
};

use super::{Icon, IconName, LiveRegion, drag::DragPreview, focus};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Space around each item. The line that shows where an item lands goes in it.
const GAP: Pixels = px(4.);
const DROP_LINE: Pixels = px(2.);

type MoveHandler = Rc<dyn Fn(&SortableMove, &mut Window, &mut App)>;

/// New place of an item of a [`Sortable`].
///
/// ```
/// # use ruxtui::SortableMove;
/// # let change = SortableMove { from: 0, to: 1 };
/// # let mut tasks = vec!["Write", "Review"];
/// let task = tasks.remove(change.from);
/// tasks.insert(change.to, task);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortableMove {
    /// Where the item is.
    pub from: usize,
    /// Where to insert it, after removing it from its old place.
    pub to: usize,
}

/// Item of a [`Sortable`]. Children go after the title, for example a
/// [`Badge`](super::Badge) or a [`Switch`](super::Switch).
pub struct SortableItem {
    id: ElementId,
    title: SharedString,
    children: Vec<AnyElement>,
}

impl SortableItem {
    /// Creates an item. The `id` must be unique in the list and stay the same when the
    /// item moves.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for SortableItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// List that the user puts in order.
///
/// Each item has a handle: drag it, or focus it and press Up, Down, Home or End. It is
/// controlled: the caller keeps the order and changes it in
/// [`on_move`](Self::on_move).
///
/// ```
/// # use ruxtui::{Sortable, SortableItem};
/// Sortable::new("tasks", "Tasks")
///     .items(["Write", "Review"].map(|task| SortableItem::new(task, task)))
///     .on_move(|change, _window, _cx| println!("{} to {}", change.from, change.to));
/// ```
#[derive(IntoElement)]
pub struct Sortable {
    id: ElementId,
    label: SharedString,
    items: Vec<SortableItem>,
    disabled: bool,
    on_move: Option<MoveHandler>,
    style: StyleRefinement,
}

impl Sortable {
    /// Creates an empty list. `label` is the name announced by screen readers. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
            disabled: false,
            on_move: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds items, in the order of the list.
    pub fn items(mut self, items: impl IntoIterator<Item = SortableItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// When disabled, the items stay where they are.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when the user moves an item.
    pub fn on_move(
        mut self,
        handler: impl Fn(&SortableMove, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move = Some(Rc::new(handler));
        self
    }
}

impl Styled for Sortable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct State {
    drag: Option<Drag>,
    /// What screen readers announce after a move with the keyboard.
    news: SharedString,
}

#[derive(Clone, Copy, PartialEq)]
struct Drag {
    from: usize,
    /// The item under the pointer, and the place where the dragged one would go: before
    /// the item with this index.
    over: Option<(usize, usize)>,
}

/// Value of a drag. GPUI offers it to every list, so it names its own.
struct Dragged {
    list: EntityId,
    from: usize,
    title: SharedString,
}

/// Where the item lands once it is out of its old place.
fn landing(from: usize, slot: usize) -> Option<usize> {
    let to = if slot > from { slot - 1 } else { slot };
    (to != from).then_some(to)
}

fn target_of_key(key: &str, from: usize, count: usize) -> Option<usize> {
    Some(match key {
        "up" => from.saturating_sub(1),
        "down" => (from + 1).min(count - 1),
        "home" => 0,
        "end" => count - 1,
        _ => return None,
    })
}

struct Row<'a> {
    index: usize,
    count: usize,
    state: &'a Entity<State>,
    on_move: Option<MoveHandler>,
}

impl Row<'_> {
    fn handle(
        &self,
        title: &SharedString,
        focus: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement {
        let (index, count) = (self.index, self.count);
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius_sm();
        let handle = div()
            .id("handle")
            .debug_selector(move || format!("ruxtui-sortable-handle-{index}"))
            .role(Role::Button)
            .aria_label(title.clone())
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(1.5))
            .rounded(radius)
            .text_color(colors.muted_foreground)
            .child(Icon::new(IconName::GripVertical));
        let Some(on_move) = self.on_move.clone() else {
            return handle.opacity(0.5);
        };
        let state = self.state.clone();
        let name = title.clone();
        let dragged = Dragged {
            list: self.state.entity_id(),
            from: index,
            title: title.clone(),
        };
        let hover = colors.muted;
        focus::track(handle, focus, cx)
            .cursor_grab()
            .hover(move |style| style.bg(hover))
            .when(focus::is_visible(focus, window), |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), radius))
            })
            .on_drag(dragged, |dragged, _, _, cx| {
                cx.new(|_| DragPreview {
                    title: dragged.title.clone(),
                    icon: None,
                })
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(to) = target_of_key(&event.keystroke.key, index, count) else {
                    return;
                };
                cx.stop_propagation();
                if to == index {
                    return;
                }
                state.update(cx, |state, cx| {
                    state.news = format!("{name}, {} / {count}", to + 1).into();
                    cx.notify();
                });
                on_move(&SortableMove { from: index, to }, window, cx);
                focus::reveal(window, cx);
            })
    }
}

/// The place that the pointer picks over an item: before or after it.
fn slot_at(index: usize, pointer: Point<Pixels>, bounds: gpui::Bounds<Pixels>) -> Option<usize> {
    bounds
        .contains(&pointer)
        .then(|| index + usize::from(pointer.y > bounds.center().y))
}

impl RenderOnce for Sortable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "list"), cx, |_, _| State::default());
        if !cx.has_active_drag() && state.read(cx).drag.is_some() {
            state.update(cx, |state, _| state.drag = None);
        }
        let list = state.entity_id();
        let count = self.items.len();
        let on_move = self.on_move.filter(|_| !self.disabled);
        let drag = state.read(cx).drag;
        let slot = drag
            .and_then(|drag| Some((drag.from, drag.over?.1)))
            .filter(|(from, slot)| landing(*from, *slot).is_some())
            .map(|(_, slot)| slot);

        let rows: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let focus =
                    focus::handle(&(self.id.clone(), item.id.to_string()).into(), window, cx);
                let row = Row {
                    index,
                    count,
                    state: &state,
                    on_move: on_move.clone(),
                };
                let handle = row.handle(&item.title, &focus, window, cx);
                let theme = cx.theme();
                let colors = &theme.colors;
                let line = || {
                    div()
                        .debug_selector(|| "ruxtui-sortable-drop".into())
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(DROP_LINE)
                        .rounded_full()
                        .bg(colors.primary)
                };
                let over = state.clone();
                div()
                    .id(item.id)
                    .role(Role::ListItem)
                    .relative()
                    .py(GAP)
                    .on_drag_move::<Dragged>(move |event, _, cx| {
                        let dragged = event.drag(cx);
                        if dragged.list != list {
                            return;
                        }
                        let from = dragged.from;
                        let slot = slot_at(index, event.event.position, event.bounds);
                        over.update(cx, |state, cx| {
                            let before = state.drag;
                            let drag = state.drag.get_or_insert(Drag { from, over: None });
                            match slot {
                                Some(slot) => drag.over = Some((index, slot)),
                                None if drag.over.is_some_and(|(row, _)| row == index) => {
                                    drag.over = None;
                                }
                                None => {}
                            }
                            if state.drag != before {
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        div()
                            .debug_selector(move || format!("ruxtui-sortable-item-{index}"))
                            .flex()
                            .items_center()
                            .gap(space::SM)
                            .px(space::SM)
                            .py(space::SM)
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(colors.border)
                            .bg(colors.card)
                            .text_color(colors.card_foreground)
                            .when(drag.is_some_and(|drag| drag.from == index), |this| {
                                this.opacity(0.5)
                            })
                            .child(handle)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(weight::MEDIUM)
                                    .child(item.title),
                            )
                            .children(item.children),
                    )
                    .when(slot == Some(index), |this| {
                        this.child(line().top(-DROP_LINE / 2.))
                    })
                    .when(slot == Some(count) && index + 1 == count, |this| {
                        this.child(line().bottom(-DROP_LINE / 2.))
                    })
            })
            .collect();

        let news = state.read(cx).news.clone();
        let mut root = div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .text_token(text::BASE);
        root.style().refine(&self.style);
        root.children(rows)
            .on_drop::<Dragged>(move |dragged, window, cx| {
                if dragged.list != list {
                    return;
                }
                let over = state.update(cx, |state, _| state.drag.take()?.over);
                let from = dragged.from;
                if let Some((_, slot)) = over
                    && let Some(to) = landing(from, slot)
                    && let Some(on_move) = &on_move
                {
                    on_move(&SortableMove { from, to }, window, cx);
                }
            })
            .child(LiveRegion::around("news", news, div().absolute()))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button,
        components::testing::{draw, press},
    };

    type Tasks = Rc<RefCell<Vec<&'static str>>>;

    fn open(cx: &mut TestAppContext, disabled: bool) -> (Tasks, &mut VisualTestContext) {
        let tasks: Tasks = Rc::new(RefCell::new(vec!["a", "b", "c", "d"]));
        let state = tasks.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            let items: Vec<_> = state
                .borrow()
                .iter()
                .map(|task| SortableItem::new(*task, *task).child(Button::new("open", "Open")))
                .collect();
            Sortable::new("tasks", "Tasks")
                .w(px(300.))
                .items(items)
                .disabled(disabled)
                .on_move(move |change, window, _| {
                    let mut tasks = state.borrow_mut();
                    let task = tasks.remove(change.from);
                    tasks.insert(change.to, task);
                    window.refresh();
                })
        });
        (tasks, cx)
    }

    /// Drags the handle to the item, near its top or its bottom, and returns where.
    fn drag(
        cx: &mut VisualTestContext,
        handle: &'static str,
        item: &'static str,
        after: bool,
    ) -> Point<Pixels> {
        let start = cx.debug_bounds(handle).unwrap().center();
        let item = cx.debug_bounds(item).unwrap();
        let y = if after {
            item.bottom() - px(2.)
        } else {
            item.top() + px(2.)
        };
        let to = point(item.center().x, y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        for position in [start + point(px(0.), px(5.)), to] {
            cx.simulate_mouse_move(position, MouseButton::Left, Modifiers::default());
        }
        to
    }

    fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    }

    #[gpui::test]
    fn dragging_shows_a_line_and_moves_the_item(cx: &mut TestAppContext) {
        let (tasks, cx) = open(cx, false);
        let to = drag(
            cx,
            "ruxtui-sortable-handle-0",
            "ruxtui-sortable-item-2",
            true,
        );
        let line = cx.debug_bounds("ruxtui-sortable-drop").unwrap();
        let item = cx.debug_bounds("ruxtui-sortable-item-2").unwrap();
        assert_eq!(line.center().y, item.bottom() + GAP);
        release(cx, to);
        assert_eq!(*tasks.borrow(), ["b", "c", "a", "d"]);
        assert!(cx.debug_bounds("ruxtui-sortable-drop").is_none());

        let to = drag(
            cx,
            "ruxtui-sortable-handle-1",
            "ruxtui-sortable-item-3",
            true,
        );
        release(cx, to);
        assert_eq!(*tasks.borrow(), ["b", "a", "d", "c"]);
        let to = drag(
            cx,
            "ruxtui-sortable-handle-3",
            "ruxtui-sortable-item-0",
            false,
        );
        release(cx, to);
        assert_eq!(*tasks.borrow(), ["c", "b", "a", "d"]);
    }

    #[gpui::test]
    fn dropping_in_the_same_place_or_outside_moves_nothing(cx: &mut TestAppContext) {
        let (tasks, cx) = open(cx, false);
        let to = drag(
            cx,
            "ruxtui-sortable-handle-1",
            "ruxtui-sortable-item-0",
            true,
        );
        assert!(cx.debug_bounds("ruxtui-sortable-drop").is_none());
        release(cx, to);

        drag(
            cx,
            "ruxtui-sortable-handle-1",
            "ruxtui-sortable-item-3",
            true,
        );
        let outside = point(px(500.), px(500.));
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::default());
        assert!(cx.debug_bounds("ruxtui-sortable-drop").is_none());
        release(cx, outside);
        assert_eq!(*tasks.borrow(), ["a", "b", "c", "d"]);
    }

    #[gpui::test]
    fn the_keyboard_moves_and_keeps_the_focus(cx: &mut TestAppContext) {
        let (tasks, cx) = open(cx, false);
        press(cx, "tab up down down");
        assert_eq!(*tasks.borrow(), ["b", "c", "a", "d"]);
        press(cx, "end home ctrl-down x");
        assert_eq!(*tasks.borrow(), ["a", "b", "c", "d"]);
        press(cx, "down up up");
        assert_eq!(*tasks.borrow(), ["a", "b", "c", "d"]);
    }

    #[gpui::test]
    fn stays_in_place_while_disabled(cx: &mut TestAppContext) {
        let (tasks, cx) = open(cx, true);
        let to = drag(
            cx,
            "ruxtui-sortable-handle-0",
            "ruxtui-sortable-item-2",
            true,
        );
        release(cx, to);
        press(cx, "tab down");
        assert_eq!(*tasks.borrow(), ["a", "b", "c", "d"]);
    }
}
