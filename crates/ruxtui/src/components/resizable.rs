use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc};

use gpui::{
    AccessibleAction, Along as _, AnyElement, App, Axis, Bounds, CursorStyle, ElementId, Entity,
    FocusHandle, Hitbox, HitboxBehavior, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Orientation, ParentElement, Pixels, RenderOnce, Role,
    SharedString, StyleRefinement, Styled, Window, canvas, div, fill, prelude::*, px,
};

use super::focus;
use crate::{ActiveTheme, tokens::space};

const LINE: f32 = 1.;
/// Area on each side of the line that also takes the pointer.
const GRAB_MARGIN: f32 = 4.;
/// Width that focus and dragging add on each side of the line.
const RING: f32 = 1.;
/// Percentage that an arrow key moves.
const STEP: f32 = 5.;
const DEFAULT_MIN: f32 = 10.;
/// Difference between two sizes that is only rounding.
const EPSILON: f32 = 0.01;

type ChangeHandler = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;

/// Panels side by side or stacked, with handles between them that change their sizes.
///
/// Sizes are percentages of the group, so the panels keep their proportions when the
/// window changes. The group is controlled: the caller keeps the sizes, passes them to
/// [`sizes`](Self::sizes) and updates them in [`on_change`](Self::on_change). Save them
/// to open the application with the same layout.
///
/// It fills its container, which needs a height. Another group can be the content of a
/// panel. The [`Styled`] methods adjust the group, for example `.border_1()`.
///
/// Each handle is a stop for Tab. The arrows move it, Home and End give the panel
/// before it its smallest and its largest size, and Enter collapses or opens a panel
/// next to it that is [`collapsible`](ResizablePanel::collapsible).
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Resizable, ResizablePanel};
/// Resizable::new("layout", "Layout")
///     .panels([
///         ResizablePanel::new("Files").min(20.).max(40.).child("Files"),
///         ResizablePanel::new("Editor").child("Editor"),
///     ])
///     .sizes([25., 75.])
///     .on_change(|sizes, _window, _cx| println!("{sizes:?}"));
/// ```
#[derive(IntoElement)]
pub struct Resizable {
    id: ElementId,
    label: SharedString,
    axis: Axis,
    panels: Vec<ResizablePanel>,
    sizes: Vec<f32>,
    grips: bool,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

/// One panel of a [`Resizable`].
///
/// Content that does not fit is cut off. Put it in a [`ScrollArea`](crate::ScrollArea)
/// to reach the rest.
pub struct ResizablePanel {
    label: SharedString,
    limits: Limits,
    children: Vec<AnyElement>,
}

impl ResizablePanel {
    /// Creates a panel of at least 10%. Screen readers announce `label` for the panel
    /// and for the handle after it.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            limits: Limits {
                min: DEFAULT_MIN,
                max: 100.,
                collapsible: false,
            },
            children: Vec::new(),
        }
    }

    /// Sets the smallest size, as a percentage of the group.
    pub fn min(mut self, min: f32) -> Self {
        self.limits.min = min;
        self
    }

    /// Sets the largest size, as a percentage of the group. It wins over a larger
    /// [`min`](Self::min).
    pub fn max(mut self, max: f32) -> Self {
        self.limits.max = max;
        self
    }

    /// Lets the panel close to a size of 0 when a handle goes well past its smallest
    /// size. Its content is not in the window while it is closed.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.limits.collapsible = collapsible;
        self
    }
}

impl ParentElement for ResizablePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Resizable {
    /// Creates a group without panels, which go side by side. Screen readers announce
    /// `label`. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            axis: Axis::Horizontal,
            panels: Vec::new(),
            sizes: Vec::new(),
            grips: false,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the direction of the panels: `Axis::Vertical` stacks them.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets the panels.
    pub fn panels(mut self, panels: impl IntoIterator<Item = ResizablePanel>) -> Self {
        self.panels = panels.into_iter().collect();
        self
    }

    /// Sets the size of each panel, as percentages. A collapsed panel has 0.
    ///
    /// Sizes outside the limits of the panels are adjusted. Without one size for each
    /// panel, all start equal.
    pub fn sizes(mut self, sizes: impl Into<Vec<f32>>) -> Self {
        self.sizes = sizes.into();
        self
    }

    /// Shows a grip on each handle, which makes it easier to notice.
    pub fn grips(mut self, grips: bool) -> Self {
        self.grips = grips;
        self
    }

    /// Called with the new size of every panel while the user moves a handle.
    pub fn on_change(mut self, handler: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Resizable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Copy)]
struct Limits {
    min: f32,
    max: f32,
    collapsible: bool,
}

impl Limits {
    fn ordered(self) -> Self {
        let max = self.max.clamp(0., 100.);
        Self {
            min: self.min.clamp(0., max),
            max,
            ..self
        }
    }
}

/// Which panels a move makes larger and which ones it makes smaller. The ones closest
/// to the handle come first.
struct Move {
    grow: Vec<usize>,
    shrink: Vec<usize>,
}

/// Distances that a [`Move`] can cover, besides 0.
struct Reach {
    /// More than 0 when it has to open a collapsed panel.
    first: f32,
    last: f32,
    /// Distance that collapses the closest panel.
    collapse: Option<f32>,
}

impl Reach {
    fn steady(&self) -> Option<Range<f32>> {
        (self.first <= self.last).then_some(self.first..self.last)
    }

    /// The possible distance closest to `wanted`.
    fn closest(&self, wanted: f32) -> f32 {
        let steady = self
            .steady()
            .map(|range| wanted.clamp(range.start, range.end));
        steady
            .into_iter()
            .chain(self.collapse)
            .fold(0., |best: f32, distance| {
                if (distance - wanted).abs() < (best - wanted).abs() {
                    distance
                } else {
                    best
                }
            })
    }

    /// Distance of an arrow key. It opens or collapses a panel at once, because a
    /// single step is not enough to get there.
    fn step(&self) -> f32 {
        let closest = self.closest(STEP);
        if closest > EPSILON {
            return closest;
        }
        let first = self.steady().map(|range| range.start);
        first
            .filter(|first| *first > EPSILON)
            .or(self.collapse)
            .unwrap_or(0.)
    }
}

#[derive(Clone)]
struct Layout {
    limits: Vec<Limits>,
    sizes: Vec<f32>,
}

impl Layout {
    /// Sizes that add up to 100 inside the limits, as close as possible to `wanted`.
    fn new(limits: Vec<Limits>, wanted: &[f32]) -> Self {
        let count = limits.len();
        let limits: Vec<_> = limits.into_iter().map(Limits::ordered).collect();
        let total: f32 = wanted.iter().sum();
        let usable = wanted.len() == count
            && wanted.iter().all(|size| *size >= 0.)
            && total.is_finite()
            && total > EPSILON;
        let wanted: Vec<_> = if usable {
            wanted.iter().map(|size| size * 100. / total).collect()
        } else {
            vec![100. / count as f32; count]
        };
        let mut layout = Self {
            limits,
            sizes: wanted,
        };
        for index in 0..count {
            if !layout.is_collapsed(index) {
                let Limits { min, max, .. } = layout.limits[index];
                layout.sizes[index] = layout.sizes[index].clamp(min, max);
            }
        }
        let mut rest = 100. - layout.sizes.iter().sum::<f32>();
        for index in (0..count).rev() {
            if !layout.is_collapsed(index) {
                let Limits { min, max, .. } = layout.limits[index];
                let size = (layout.sizes[index] + rest).clamp(min, max);
                rest -= size - layout.sizes[index];
                layout.sizes[index] = size;
            }
        }
        let total = 100. - rest;
        if rest.abs() > EPSILON && total > EPSILON {
            // The limits leave no way to fill the group, so filling it wins.
            for size in &mut layout.sizes {
                *size *= 100. / total;
            }
        }
        layout
    }

    fn is_collapsed(&self, index: usize) -> bool {
        self.limits[index].collapsible && self.sizes[index] < EPSILON
    }

    /// Move of the handle after the panel `handle`, towards the end or the start.
    fn toward(&self, handle: usize, end: bool) -> Move {
        let before = (0..=handle).rev().collect();
        let after = (handle + 1..self.sizes.len()).collect();
        if end {
            Move {
                grow: before,
                shrink: after,
            }
        } else {
            Move {
                grow: after,
                shrink: before,
            }
        }
    }

    /// How much a panel can grow. Only the handle next to it opens a collapsed one.
    fn room(&self, index: usize, closest: bool) -> f32 {
        if self.is_collapsed(index) && !closest {
            0.
        } else {
            (self.limits[index].max - self.sizes[index]).max(0.)
        }
    }

    fn total_room(&self, panels: &[usize]) -> f32 {
        panels
            .iter()
            .enumerate()
            .map(|(position, index)| self.room(*index, position == 0))
            .sum()
    }

    /// How much a panel can shrink without collapsing.
    fn spare(&self, index: usize) -> f32 {
        (self.sizes[index] - self.limits[index].min).max(0.)
    }

    fn reach(&self, Move { grow, shrink }: &Move) -> Reach {
        let room = self.total_room(grow);
        let spare: f32 = shrink.iter().map(|index| self.spare(*index)).sum();
        let opens = self.is_collapsed(grow[0]);
        let first = if opens { self.limits[grow[0]].min } else { 0. };
        let closest = shrink[0];
        let collapses = self.limits[closest].collapsible && !self.is_collapsed(closest);
        let collapse = spare + self.limits[closest].min;
        Reach {
            first,
            last: spare.min(room),
            collapse: (collapses && collapse >= first && collapse <= room + EPSILON)
                .then_some(collapse),
        }
    }

    /// Sizes after a move. The closest panels change first, and the next ones only
    /// once those are at their limits.
    fn apply(&self, Move { grow, shrink }: &Move, distance: f32, collapse: bool) -> Vec<f32> {
        let mut sizes = self.sizes.clone();
        let mut left = distance;
        for (position, index) in shrink.iter().enumerate() {
            let taken = if collapse && position == 0 {
                sizes[*index]
            } else {
                self.spare(*index).min(left.max(0.))
            };
            sizes[*index] -= taken;
            left -= taken;
        }
        let mut left = distance;
        for (position, index) in grow.iter().enumerate() {
            let given = self.room(*index, position == 0).min(left);
            sizes[*index] += given;
            left -= given;
        }
        sizes
    }

    fn go(&self, direction: &Move, reach: &Reach, distance: f32) -> Vec<f32> {
        let collapse = distance > reach.last + EPSILON && reach.collapse == Some(distance);
        self.apply(direction, distance, collapse)
    }

    /// Sizes after dragging a handle by `distance`, which is negative towards the start.
    fn drag(&self, handle: usize, distance: f32) -> Vec<f32> {
        let direction = self.toward(handle, distance > 0.);
        let reach = self.reach(&direction);
        self.go(&direction, &reach, reach.closest(distance.abs()))
    }

    fn step(&self, handle: usize, end: bool) -> Vec<f32> {
        let direction = self.toward(handle, end);
        let reach = self.reach(&direction);
        self.go(&direction, &reach, reach.step())
    }

    /// Gives the panel before the handle its smallest open size, or its largest one.
    fn jump(&self, handle: usize, end: bool) -> Vec<f32> {
        let direction = self.toward(handle, end);
        let wanted = if end {
            self.room(handle, true)
        } else {
            self.spare(handle)
        };
        match self.reach(&direction).steady() {
            Some(range) => {
                let distance = wanted.clamp(range.start, range.end);
                self.apply(&direction, distance, false)
            }
            None => self.sizes.clone(),
        }
    }

    /// Opens the collapsed panel next to the handle, or collapses one that can be.
    /// `opened` has the size of each panel before it collapsed.
    fn toggle(&self, handle: usize, opened: &HashMap<usize, f32>) -> Vec<f32> {
        let sides = [(handle, true), (handle + 1, false)];
        if let Some((index, end)) = sides
            .into_iter()
            .find(|(index, _)| self.is_collapsed(*index))
        {
            let direction = self.toward(handle, end);
            let reach = self.reach(&direction);
            let size = opened.get(&index).copied().unwrap_or(DEFAULT_MIN);
            let distance = match reach.steady() {
                Some(range) => size.clamp(range.start, range.end),
                None => reach.collapse.unwrap_or(0.),
            };
            return self.go(&direction, &reach, distance);
        }
        let collapsed = sides.into_iter().find_map(|(index, is_before)| {
            let direction = self.toward(handle, !is_before);
            let size = self.sizes[index];
            (self.limits[index].collapsible && self.total_room(&direction.grow) + EPSILON >= size)
                .then(|| self.apply(&direction, size, true))
        });
        collapsed.unwrap_or_else(|| self.sizes.clone())
    }

    /// Sizes that the handle can give to the panel before it.
    fn range(&self, handle: usize) -> Range<f32> {
        let size = self.sizes[handle];
        let limits = self.limits[handle];
        let shrink = self.reach(&self.toward(handle, false));
        let grow = self.reach(&self.toward(handle, true));
        let smallest = match shrink.collapse {
            Some(_) => 0.,
            None => size - self.spare(handle).min(shrink.last),
        };
        let growth = grow
            .steady()
            .map_or(0., |range| range.end)
            .max(grow.collapse.unwrap_or(0.));
        smallest..(size + growth).min(limits.max).max(size)
    }
}

#[derive(Default)]
struct State {
    hovered: Option<usize>,
    drag: Option<Drag>,
    /// Last size of each panel while it was open.
    opened: HashMap<usize, f32>,
}

#[derive(Clone)]
struct Drag {
    handle: usize,
    pointer: Pixels,
    /// Layout at the press. Moving the pointer back brings it back.
    start: Layout,
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    axis: Axis,
    layout: Layout,
    state: Entity<State>,
    on_change: Option<ChangeHandler>,
}

impl Behavior {
    fn change(&self, sizes: Vec<f32>, window: &mut Window, cx: &mut App) {
        let changed = sizes
            .iter()
            .zip(&self.layout.sizes)
            .any(|(new, old)| (new - old).abs() > EPSILON);
        if changed && let Some(on_change) = &self.on_change {
            on_change(&sizes, window, cx);
        }
    }

    fn on_key_down(&self, handle: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let layout = &self.layout;
        let sizes = match (keystroke.key.as_str(), self.axis) {
            ("left", Axis::Horizontal) | ("up", Axis::Vertical) => layout.step(handle, false),
            ("right", Axis::Horizontal) | ("down", Axis::Vertical) => layout.step(handle, true),
            ("home", _) => layout.jump(handle, false),
            ("end", _) => layout.jump(handle, true),
            ("enter", _) => layout.toggle(handle, &self.state.read(cx).opened),
            _ => return,
        };
        self.change(sizes, window, cx);
        cx.stop_propagation();
    }

    fn set_drag(&self, drag: Option<Drag>, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.drag = drag;
            cx.notify();
        });
    }

    /// Takes the pointer on one handle.
    fn listen_to_handle(
        &self,
        handle: usize,
        hitbox: Hitbox,
        focus: FocusHandle,
        window: &mut Window,
    ) {
        let press = self.clone();
        let hover = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let is_press = phase.bubble() && event.button == MouseButton::Left;
            if !is_press || !hitbox.is_hovered(window) {
                return;
            }
            window.focus(&focus, cx);
            window.prevent_default();
            let drag = Drag {
                handle,
                pointer: event.position.along(press.axis),
                start: press.layout.clone(),
            };
            press.set_drag(Some(drag), cx);
        });
        let state = self.state.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            let hovered = hover.is_hovered(window);
            if phase.bubble() && hovered != (state.read(cx).hovered == Some(handle)) {
                state.update(cx, |state, cx| {
                    state.hovered = hovered.then_some(handle);
                    cx.notify();
                });
            }
        });
    }

    /// Follows a drag. It listens on the window so that the drag goes on when the
    /// pointer leaves the handle. `room` is the length that the panels share.
    fn listen_to_drag(self, room: Pixels, window: &mut Window) {
        let release = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            let Some(drag) = self.state.read(cx).drag.clone() else {
                return;
            };
            let released = event.pressed_button != Some(MouseButton::Left);
            if released || drag.start.sizes.len() != self.layout.sizes.len() {
                // The button was released outside the window, or the panels changed.
                return self.set_drag(None, cx);
            }
            let moved = event.position.along(self.axis) - drag.pointer;
            let distance = moved / room.max(px(1.)) * 100.;
            self.change(drag.start.drag(drag.handle, distance), window, cx);
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && release.state.read(cx).drag.is_some() {
                release.set_drag(None, cx);
            }
        });
    }
}

/// Adds `margin` on the sides of a line that divides `axis`.
fn widen(line: Bounds<Pixels>, axis: Axis, margin: f32) -> Bounds<Pixels> {
    Bounds {
        origin: line.origin.apply_along(axis, |start| start - px(margin)),
        size: line.size.apply_along(axis, |width| width + px(margin * 2.)),
    }
}

fn paint_handle(
    line: Bounds<Pixels>,
    axis: Axis,
    highlight: Option<f32>,
    grip: bool,
    window: &mut Window,
    cx: &App,
) {
    let colors = &cx.theme().colors;
    if let Some(margin) = highlight {
        window.paint_quad(fill(widen(line, axis, margin), colors.ring));
    }
    if grip {
        let rem = window.rem_size();
        let (width, length) = (space::XS.to_pixels(rem), space::XL.to_pixels(rem));
        let size = line
            .size
            .apply_along(axis, |_| width)
            .apply_along(axis.invert(), |available| length.min(available));
        let color = if highlight.is_some() {
            colors.ring
        } else {
            colors.border
        };
        window.paint_quad(
            fill(Bounds::centered_at(line.center(), size), color).corner_radii(width / 2.),
        );
    }
}

impl RenderOnce for Resizable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let axis = self.axis;
        let limits = self.panels.iter().map(|panel| panel.limits).collect();
        let layout = Layout::new(limits, &self.sizes);
        let state =
            window.use_keyed_state((self.id.clone(), "handles"), cx, |_, _| State::default());
        state.update(cx, |state, _| {
            // Dragging goes through the smallest size before it collapses a panel.
            if state.drag.is_none() {
                for (index, size) in layout.sizes.iter().enumerate() {
                    if !layout.is_collapsed(index) {
                        state.opened.insert(index, *size);
                    }
                }
            }
        });
        let handles: Vec<_> = (1..self.panels.len())
            .map(|index| {
                let id = (self.id.clone(), format!("handle-{index}")).into();
                focus::handle(&id, window, cx)
            })
            .collect();
        let behavior = Behavior {
            axis,
            layout,
            state,
            on_change: self.on_change,
        };
        let highlights: Vec<_> = {
            let state = behavior.state.read(cx);
            let dragged = state.drag.as_ref().map(|drag| drag.handle);
            handles
                .iter()
                .enumerate()
                .map(|(index, focus)| {
                    if dragged == Some(index) || focus::is_visible(focus, window) {
                        Some(RING)
                    } else {
                        (state.hovered == Some(index) && dragged.is_none()).then_some(0.)
                    }
                })
                .collect()
        };
        let border = cx.theme().colors.border;
        let lines: Rc<RefCell<Vec<Bounds<Pixels>>>> = Rc::default();

        let mut row = div()
            .relative()
            .flex()
            .size_full()
            .when(axis == Axis::Vertical, |this| this.flex_col());
        for (index, panel) in self.panels.into_iter().enumerate() {
            let label = panel.label.clone();
            let content = (!behavior.layout.is_collapsed(index)).then_some(panel.children);
            row = row.child(
                div()
                    .id(("panel", index))
                    .debug_selector(move || format!("ruxtui-resizable-panel-{index}"))
                    .role(Role::Group)
                    .aria_label(panel.label)
                    .flex_basis(px(0.))
                    .flex_grow(behavior.layout.sizes[index])
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .children(content.into_iter().flatten()),
            );
            let Some(focus) = handles.get(index) else {
                continue;
            };
            let range = behavior.layout.range(index);
            let measured = lines.clone();
            let line = div()
                .id(("handle", index))
                .debug_selector(move || format!("ruxtui-resizable-handle-{index}"))
                .role(Role::Splitter)
                .aria_label(label)
                .aria_orientation(match axis {
                    Axis::Horizontal => Orientation::Vertical,
                    Axis::Vertical => Orientation::Horizontal,
                })
                .aria_numeric_value(behavior.layout.sizes[index].round().into())
                .aria_min_numeric_value(range.start.round().into())
                .aria_max_numeric_value(range.end.round().into())
                .aria_numeric_value_step(STEP.into())
                .relative()
                .flex_none()
                .map(|this| match axis {
                    Axis::Horizontal => this.w(px(LINE)).h_full(),
                    Axis::Vertical => this.h(px(LINE)).w_full(),
                })
                .bg(border)
                .child(
                    canvas(
                        move |bounds, _, _| measured.borrow_mut().push(bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                );
            let (keys, increment, decrement) =
                (behavior.clone(), behavior.clone(), behavior.clone());
            row = row.child(
                focus::track(line, focus, cx)
                    .on_key_down(move |event, window, cx| {
                        keys.on_key_down(index, event, window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        increment.change(increment.layout.step(index, true), window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        decrement.change(decrement.layout.step(index, false), window, cx);
                    }),
            );
        }
        let grips = self.grips;
        // After every panel, or their content would cover the handles.
        let row = row.child(
            canvas(
                move |_, window, _| {
                    let lines = lines.take();
                    lines
                        .into_iter()
                        .map(|line| {
                            let area = widen(line, axis, GRAB_MARGIN);
                            let behavior = HitboxBehavior::BlockMouseExceptScroll;
                            (line, window.insert_hitbox(area, behavior))
                        })
                        .collect::<Vec<_>>()
                },
                move |bounds, areas, window, cx| {
                    let cursor = match axis {
                        Axis::Horizontal => CursorStyle::ResizeColumn,
                        Axis::Vertical => CursorStyle::ResizeRow,
                    };
                    if behavior.state.read(cx).drag.is_some() {
                        window.set_window_cursor_style(cursor);
                    }
                    let room = bounds.size.along(axis) - px(LINE) * areas.len() as f32;
                    for (index, ((line, hitbox), focus)) in
                        areas.into_iter().zip(handles).enumerate()
                    {
                        window.set_cursor_style(cursor, &hitbox);
                        paint_handle(line, axis, highlights[index], grips, window, cx);
                        behavior.listen_to_handle(index, hitbox, focus, window);
                    }
                    behavior.listen_to_drag(room, window);
                },
            )
            .absolute()
            .size_full(),
        );

        let mut group = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .size_full();
        group.style().refine(&self.style);
        group.child(row)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, Point, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, measure, press, size_of},
    };

    const PANELS: [&str; 3] = [
        "ruxtui-resizable-panel-0",
        "ruxtui-resizable-panel-1",
        "ruxtui-resizable-panel-2",
    ];
    const HANDLES: [&str; 2] = ["ruxtui-resizable-handle-0", "ruxtui-resizable-handle-1"];

    type Sizes = Rc<RefCell<Vec<f32>>>;

    fn sidebar() -> ResizablePanel {
        ResizablePanel::new("Files")
            .min(20.)
            .max(40.)
            .collapsible(true)
    }

    fn panel() -> ResizablePanel {
        ResizablePanel::new("Editor")
    }

    /// Opens a group in which 1% is 2px.
    fn open(
        cx: &mut TestAppContext,
        axis: Axis,
        sizes: impl Into<Vec<f32>>,
        panels: impl Fn() -> Vec<ResizablePanel> + 'static,
    ) -> (Sizes, &mut VisualTestContext) {
        let sizes = Rc::new(RefCell::new(sizes.into()));
        let state = sizes.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            let panels = panels();
            let sizes = state.borrow().clone();
            let length = px(200. + panels.len() as f32 - 1.);
            div().size(length).child(
                Resizable::new("layout", "Layout")
                    .axis(axis)
                    .grips(true)
                    .panels(panels)
                    .sizes(sizes)
                    .on_change(move |sizes, window, _| {
                        *state.borrow_mut() = sizes.to_vec();
                        window.refresh();
                    }),
            )
        });
        (sizes, cx)
    }

    fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
        cx.debug_bounds(selector).unwrap().center()
    }

    fn assert_sizes(sizes: &Sizes, expected: &[f32], step: &str) {
        let sizes = sizes.borrow();
        let close = sizes.len() == expected.len()
            && sizes.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.1);
        assert!(close, "{step}: {sizes:?} instead of {expected:?}");
    }

    fn layout(limits: &[(f32, f32, bool)], sizes: &[f32]) -> Layout {
        let limits = limits
            .iter()
            .map(|&(min, max, collapsible)| Limits {
                min,
                max,
                collapsible,
            })
            .collect();
        Layout::new(limits, sizes)
    }

    #[gpui::test]
    fn panels_share_the_space_beside_the_lines(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, Axis::Horizontal, [25., 25., 50.], || {
            vec![panel(), panel(), panel()]
        });
        assert_eq!(measure(cx), (202., 202.));
        assert_eq!(
            PANELS.map(|panel| size_of(cx, panel)),
            [(50., 202.), (50., 202.), (100., 202.)]
        );
        assert_eq!(size_of(cx, HANDLES[0]), (1., 202.));
    }

    #[gpui::test]
    fn dragging_goes_on_outside_the_handle(cx: &mut TestAppContext) {
        let (sizes, cx) = open(cx, Axis::Horizontal, [50., 50.], || vec![panel(), panel()]);
        // Beside the line, but still in the area that takes the pointer.
        let start = center(cx, HANDLES[0]) + point(px(4.), px(0.));
        cx.simulate_mouse_move(start, None, Modifiers::default());
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        for (x, y, expected) in [
            (20., 0., [60., 40.]),
            (-40., 300., [30., 70.]),
            (-500., 300., [10., 90.]),
            (500., -300., [90., 10.]),
            (0., 0., [50., 50.]),
        ] {
            let pointer = start + point(px(x), px(y));
            cx.simulate_mouse_move(pointer, MouseButton::Left, Modifiers::default());
            assert_sizes(&sizes, &expected, &format!("{x}"));
        }
        cx.simulate_mouse_up(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(start + point(px(40.), px(0.)), None, Modifiers::default());
        assert_sizes(&sizes, &[50., 50.], "after the release");
    }

    #[gpui::test]
    fn stacked_panels_follow_the_vertical_axis(cx: &mut TestAppContext) {
        let (sizes, cx) = open(cx, Axis::Vertical, [50., 50.], || vec![panel(), panel()]);
        assert_eq!(size_of(cx, PANELS[0]), (201., 100.));
        assert_eq!(size_of(cx, HANDLES[0]), (201., 1.));
        let start = center(cx, HANDLES[0]);
        let end = start + point(px(70.), px(20.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        assert_sizes(&sizes, &[60., 40.], "drag");
        for (key, first) in [("down", 65.), ("up", 60.), ("left", 60.), ("right", 60.)] {
            press(cx, key);
            assert_sizes(&sizes, &[first, 100. - first], key);
        }
    }

    #[gpui::test]
    fn a_release_outside_the_window_ends_the_drag(cx: &mut TestAppContext) {
        let (sizes, cx) = open(cx, Axis::Horizontal, [50., 50.], || vec![panel(), panel()]);
        let start = center(cx, HANDLES[0]);
        let end = start + point(px(20.), px(0.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, None, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        assert_sizes(&sizes, &[50., 50.], "drag");
    }

    #[gpui::test]
    fn dragging_far_past_the_limit_collapses(cx: &mut TestAppContext) {
        let (sizes, cx) = open(cx, Axis::Horizontal, [30., 70.], || {
            vec![sidebar().child(Button::new("new", "New")), panel()]
        });
        let start = center(cx, HANDLES[0]);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        for (x, first) in [(-38., 20.), (-42., 0.), (-38., 20.), (60., 40.), (-60., 0.)] {
            let pointer = start + point(px(x), px(0.));
            cx.simulate_mouse_move(pointer, MouseButton::Left, Modifiers::default());
            assert_sizes(&sizes, &[first, 100. - first], &format!("{x}"));
        }
        let end = start - point(px(60.), px(0.));
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        assert_eq!(size_of(cx, PANELS[0]).0, 0.);

        press(cx, "enter");
        assert_sizes(&sizes, &[30., 70.], "the size before the drag");
    }

    #[gpui::test]
    fn keys_move_the_handle(cx: &mut TestAppContext) {
        let (sizes, cx) = open(cx, Axis::Horizontal, [30., 70.], || {
            vec![sidebar(), panel()]
        });
        press(cx, "tab");
        for (key, first) in [
            ("right", 35.),
            ("end", 40.),
            ("right", 40.),
            ("home", 20.),
            ("home", 20.),
            ("left", 0.),
            ("left", 0.),
            ("home", 0.),
            ("right", 20.),
            ("right", 25.),
            ("enter", 0.),
            ("enter", 25.),
            ("ctrl-left", 25.),
            ("up", 25.),
            ("a", 25.),
        ] {
            press(cx, key);
            assert_sizes(&sizes, &[first, 100. - first], key);
        }
    }

    #[gpui::test]
    fn tab_goes_through_panels_and_handles_in_order(cx: &mut TestAppContext) {
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let log = clicks.clone();
        let (sizes, cx) = open(cx, Axis::Horizontal, [30., 70.], move || {
            let button = |name: &'static str| {
                let log = log.clone();
                Button::new(name, name).on_click(move |_, _, _| log.borrow_mut().push(name))
            };
            vec![sidebar().child(button("one")), panel().child(button("two"))]
        });
        press(cx, "tab enter tab right tab enter");
        assert_eq!(*clicks.borrow(), ["one", "two"]);
        assert_sizes(&sizes, &[35., 65.], "the handle is between the buttons");

        // The content of a collapsed panel is out of reach.
        press(cx, "shift-tab enter shift-tab enter");
        assert_sizes(&sizes, &[0., 100.], "collapsed");
        assert_eq!(*clicks.borrow(), ["one", "two", "two"]);
    }

    #[gpui::test]
    fn the_content_of_the_panels_takes_the_pointer(cx: &mut TestAppContext) {
        let clicks = Rc::new(RefCell::new(0));
        let log = clicks.clone();
        let (_, cx) = open(cx, Axis::Horizontal, [50., 50.], move || {
            let log = log.clone();
            let cover = div()
                .id("cover")
                .size_full()
                .on_click(move |_, _, _| *log.borrow_mut() += 1);
            vec![panel().child(cover), panel()]
        });
        click(cx, PANELS[0]);
        assert_eq!(*clicks.borrow(), 1);
        let beside = center(cx, HANDLES[0]) - point(px(3.), px(0.));
        cx.simulate_click(beside, Modifiers::default());
        assert_eq!(*clicks.borrow(), 1);
    }

    #[gpui::test]
    fn a_group_inside_a_panel_moves_on_its_own(cx: &mut TestAppContext) {
        let inner = Rc::new(RefCell::new(vec![50., 50.]));
        let state = inner.clone();
        let (outer, cx) = open(cx, Axis::Horizontal, [50., 50.], move || {
            let state = state.clone();
            let sizes = state.borrow().clone();
            let nested = Resizable::new("nested", "Nested")
                .axis(Axis::Vertical)
                .panels([
                    ResizablePanel::new("Top")
                        .child(div().debug_selector(|| "top".into()).size_full()),
                    ResizablePanel::new("Bottom"),
                ])
                .sizes(sizes)
                .on_change(move |sizes, window, _| {
                    *state.borrow_mut() = sizes.to_vec();
                    window.refresh();
                });
            vec![panel(), panel().child(nested)]
        });
        assert_eq!(size_of(cx, "top"), (100., 100.));
        let start = center(cx, "top") + point(px(0.), px(50.));
        let end = start + point(px(-90.), px(20.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        assert_sizes(&inner, &[60., 40.], "inner");
        assert_sizes(&outer, &[50., 50.], "outer");
    }

    #[gpui::test]
    fn the_proportions_survive_another_size(cx: &mut TestAppContext) {
        let width = Rc::new(RefCell::new(201.));
        let state = width.clone();
        let cx = draw(cx, move || {
            div().h(px(50.)).w(px(*state.borrow())).child(
                Resizable::new("layout", "Layout")
                    .panels([panel(), panel()])
                    .sizes([25., 75.]),
            )
        });
        assert_eq!(size_of(cx, PANELS[0]).0, 50.);
        *width.borrow_mut() = 401.;
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(size_of(cx, PANELS[0]).0, 100.);
        // Without a handler, nothing moves.
        press(cx, "tab right");
        assert_eq!(size_of(cx, PANELS[0]).0, 100.);
    }

    #[gpui::test]
    fn removing_a_panel_ends_the_drag(cx: &mut TestAppContext) {
        let count = Rc::new(RefCell::new(3));
        let state = count.clone();
        let (sizes, cx) = open(cx, Axis::Horizontal, Vec::new(), move || {
            (0..*state.borrow()).map(|_| panel()).collect()
        });
        let start = center(cx, HANDLES[1]);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        *count.borrow_mut() = 2;
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let end = start + point(px(20.), px(0.));
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        assert!(sizes.borrow().is_empty());
    }

    #[gpui::test]
    fn announces_splitters_with_their_range(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, Axis::Horizontal, [30., 70.], || {
            vec![sidebar(), panel()]
        });
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        for part in ["Layout", "\"Splitter\"", "Files", "Editor", "Vertical"] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
    }

    #[test]
    fn the_range_counts_the_limits_of_both_sides() {
        let free = (10., 100., false);
        let sidebar = (20., 40., true);
        assert_eq!(layout(&[free, free], &[50., 50.]).range(0), 10.0..90.);
        assert_eq!(layout(&[sidebar, free], &[30., 70.]).range(0), 0.0..40.);
        assert_eq!(layout(&[sidebar, free], &[0., 100.]).range(0), 0.0..40.);
        assert_eq!(layout(&[free, sidebar], &[70., 30.]).range(0), 60.0..100.);
        let fixed = (50., 50., false);
        assert_eq!(layout(&[fixed, free], &[50., 50.]).range(0), 50.0..50.);
    }

    #[test]
    fn a_move_goes_on_to_the_panels_behind() {
        let free = (10., 100., false);
        let three = layout(&[free, free, free], &[30., 30., 40.]);
        assert_eq!(three.drag(0, 30.), [60., 10., 30.]);
        assert_eq!(three.drag(1, -30.), [20., 10., 70.]);
        assert_eq!(three.drag(0, 90.), [80., 10., 10.]);
        let capped = layout(&[free, (10., 35., false), free], &[30., 30., 40.]);
        assert_eq!(capped.drag(1, 20.), [45., 35., 20.]);
    }

    #[test]
    fn a_collapsed_panel_opens_only_with_its_own_handles() {
        let free = (10., 100., false);
        let side = (20., 100., true);
        let closed = layout(&[side, (10., 50., false), free], &[0., 50., 50.]);
        assert_eq!(closed.drag(1, 30.), [0., 50., 50.]);
        assert_eq!(closed.drag(0, 9.), [0., 50., 50.]);
        assert_eq!(closed.drag(0, 11.), [20., 30., 50.]);
        // The editor is at its limit, so the space comes from the last panel.
        let tight = layout(&[side, free, free], &[0., 10., 90.]);
        assert_eq!(tight.toggle(0, &HashMap::new()), [20., 10., 70.]);
    }

    #[test]
    fn enter_works_on_either_side_of_the_handle() {
        let free = (10., 100., false);
        let side = (20., 100., true);
        let last = layout(&[free, side], &[70., 30.]);
        assert_eq!(last.toggle(0, &HashMap::new()), [100., 0.]);
        let closed = layout(&[free, side], &[100., 0.]);
        let opened = HashMap::from([(1, 30.)]);
        assert_eq!(closed.toggle(0, &opened), [70., 30.]);
        // Nothing can collapse, or nothing can take the space.
        assert_eq!(
            layout(&[free, free], &[50., 50.]).toggle(0, &opened),
            [50., 50.]
        );
        let capped = layout(&[side, (10., 60., false)], &[50., 50.]);
        assert_eq!(capped.toggle(0, &opened), [50., 50.]);
        assert_eq!(capped.drag(0, -90.), [40., 60.]);
    }

    #[test]
    fn opening_a_panel_can_collapse_the_other() {
        let side = (60., 100., true);
        let two = layout(&[side, side], &[0., 100.]);
        assert_eq!(two.jump(0, true), [0., 100.]);
        assert_eq!(two.step(0, true), [100., 0.]);
        assert_eq!(two.toggle(0, &HashMap::new()), [100., 0.]);
    }

    #[test]
    fn sizes_always_fill_the_group_inside_the_limits() {
        let free = (10., 100., false);
        let side = (20., 40., true);
        for (sizes, expected) in [
            (&[][..], [40., 60.]),
            (&[1., 3.], [25., 75.]),
            (&[0., 100.], [0., 100.]),
            (&[5., 95.], [20., 80.]),
            (&[80., 20.], [40., 60.]),
            (&[0., 0.], [40., 60.]),
            (&[-10., 110.], [40., 60.]),
            (&[f32::NAN, 50.], [40., 60.]),
            (&[f32::INFINITY, 50.], [40., 60.]),
            (&[20., 30., 50.], [40., 60.]),
        ] {
            assert_eq!(layout(&[side, free], sizes).sizes, expected, "{sizes:?}");
        }
        let small = (10., 25., false);
        assert_eq!(layout(&[small, small], &[]).sizes, [50., 50.]);
        let crossed = layout(&[(30., 20., false), free], &[50., 50.]);
        assert_eq!(crossed.sizes, [20., 80.]);
        assert!(layout(&[], &[]).sizes.is_empty());
    }
}
