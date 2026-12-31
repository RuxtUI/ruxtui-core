use gpui::{
    AbsoluteLength, Along as _, AnyElement, App, Axis, Bounds, Div, ElementId, Entity, FocusHandle,
    Hitbox, HitboxBehavior, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, Role, ScrollHandle, SharedString,
    StyleRefinement, Styled, Window, canvas, div, fill, prelude::*, px,
};

use super::{focus, selection};
use crate::ActiveTheme;

const BAR: f32 = 10.;
const THUMB: f32 = 7.;
/// Space between the thumb and the edges of the area.
const THUMB_MARGIN: f32 = 1.;
const MIN_THUMB_LENGTH: f32 = 18.;
/// Distance that an arrow key moves.
const LINE: f32 = 40.;
/// Part of the visible length that a page moves. The rest stays as context.
const PAGE: f32 = 0.9;

/// Directions in which a [`ScrollArea`] moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxes {
    /// Up and down. The content is as wide as the area.
    #[default]
    Vertical,
    /// Left and right. The content is as wide as it needs to be, so text only wraps
    /// where it has a width of its own.
    Horizontal,
    /// Both, with content sized as in [`Horizontal`](Self::Horizontal).
    Both,
}

impl ScrollAxes {
    fn contains(self, axis: Axis) -> bool {
        match self {
            Self::Vertical => axis == Axis::Vertical,
            Self::Horizontal => axis == Axis::Horizontal,
            Self::Both => true,
        }
    }

    /// Axis of Page Up, Page Down, Home and End.
    fn main(self) -> Axis {
        match self {
            Self::Vertical | Self::Both => Axis::Vertical,
            Self::Horizontal => Axis::Horizontal,
        }
    }
}

/// Container with thin scrollbars, which appear when the content does not fit.
///
/// Give it a size with the [`Styled`] methods, for example `.h(px(240.))` or
/// `.max_h(px(240.))`. Put padding on the content, so that it scrolls too.
///
/// While the content does not fit, the area is a stop for Tab. The arrows, Page Up,
/// Page Down, Home and End scroll it, also from a control inside that does not use
/// the key. When the keyboard moves focus to a control of this library that is out of
/// sight, the area scrolls just enough to show it.
///
/// ```
/// # use gpui::{ParentElement, Styled, div, px};
/// # use ruxtui::ScrollArea;
/// ScrollArea::new("versions", "Versions")
///     .h(px(240.))
///     .child(div().p(px(16.)).children((1..50).map(|n| div().child(format!("1.{n}")))));
/// ```
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    label: SharedString,
    axes: ScrollAxes,
    handle: Option<ScrollHandle>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ScrollArea {
    /// Creates an area that scrolls vertically. Screen readers announce `label`. The
    /// `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            axes: ScrollAxes::default(),
            handle: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the directions in which it scrolls.
    pub fn axes(mut self, axes: ScrollAxes) -> Self {
        self.axes = axes;
        self
    }

    /// Lets a component of the library scroll it.
    pub(super) fn handle(mut self, handle: ScrollHandle) -> Self {
        self.handle = Some(handle);
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ScrollArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct State {
    scroll: ScrollHandle,
    /// Offset on screen. The one in `scroll` is already ahead of it after an event.
    painted: Point<Pixels>,
    overflows: bool,
    hovered: Option<Axis>,
    drag: Option<Drag>,
}

#[derive(Clone, Copy)]
struct Drag {
    axis: Axis,
    /// Distance from the start of the thumb to the pointer.
    grab: Pixels,
}

/// Keyboard, wheel and thin scrollbars of a scrolling element, shared with the other
/// components that scroll.
#[derive(Clone)]
pub(super) struct Scrolling {
    axes: ScrollAxes,
    state: Entity<State>,
}

impl Scrolling {
    pub(super) fn new(id: &ElementId, axes: ScrollAxes, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state((id.clone(), "scroll"), cx, |_, _| State::default());
        Self { axes, state }
    }

    /// The element that scrolls has to track this handle.
    pub(super) fn handle(&self, cx: &App) -> ScrollHandle {
        self.state.read(cx).scroll.clone()
    }

    /// For an element that brings its own handle.
    pub(super) fn follow(&self, handle: &ScrollHandle, cx: &mut App) {
        self.state
            .update(cx, |state, _| state.scroll = handle.clone());
    }

    /// Whether the content did not fit in the last frame.
    pub(super) fn overflows(&self, cx: &App) -> bool {
        self.state.read(cx).overflows
    }

    /// Lays the scrollbars over the parent, which must come after the element that
    /// scrolls. `focus` is the handle of what is around both.
    pub(super) fn bars(&self, focus: &FocusHandle) -> impl IntoElement + use<> {
        let (behavior, bars, focus) = (self.clone(), self.clone(), focus.clone());
        canvas(
            move |_, window, cx| {
                behavior.reveal(&focus, window, cx);
                behavior.prepaint(window, cx)
            },
            move |_, visible, window, cx| {
                for (bar, hitbox) in visible {
                    bars.paint_bar(bar, hitbox, window, cx);
                }
            },
        )
        .absolute()
        .size_full()
    }

    /// Longest distance the content can move.
    fn limit(&self, axis: Axis, cx: &App) -> Pixels {
        if self.axes.contains(axis) {
            self.state.read(cx).scroll.max_offset().along(axis)
        } else {
            Pixels::ZERO
        }
    }

    fn clamp(&self, offset: Point<Pixels>, cx: &App) -> Point<Pixels> {
        [Axis::Horizontal, Axis::Vertical]
            .into_iter()
            .fold(offset, |offset, axis| {
                let limit = self.limit(axis, cx);
                offset.apply_along(axis, |value| value.clamp(-limit, Pixels::ZERO))
            })
    }

    /// Moves the content by `distance`. Returns false at the end of the way.
    fn scroll_by(&self, axis: Axis, distance: Pixels, cx: &mut App) -> bool {
        let scroll = self.state.read(cx).scroll.clone();
        let current = self.clamp(scroll.offset(), cx);
        let next = self.clamp(current.apply_along(axis, |value| value - distance), cx);
        if next == current {
            return false;
        }
        scroll.set_offset(next);
        self.state.update(cx, |_, cx| cx.notify());
        true
    }

    fn page(&self, axis: Axis, cx: &App) -> Pixels {
        self.state.read(cx).scroll.bounds().size.along(axis) * PAGE
    }

    pub(super) fn on_key_down(&self, event: &KeyDownEvent, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let main = self.axes.main();
        let (axis, distance) = match keystroke.key.as_str() {
            "up" => (Axis::Vertical, px(-LINE)),
            "down" => (Axis::Vertical, px(LINE)),
            "left" => (Axis::Horizontal, px(-LINE)),
            "right" => (Axis::Horizontal, px(LINE)),
            "pageup" => (main, -self.page(main, cx)),
            "pagedown" => (main, self.page(main, cx)),
            "home" => (main, -self.limit(main, cx)),
            "end" => (main, self.limit(main, cx)),
            _ => return,
        };
        // At the end of the way, the key goes on to an area around this one.
        if self.scroll_by(axis, distance, cx) {
            cx.stop_propagation();
        }
    }

    /// Keeps the wheel from also scrolling an area around this one, until this one
    /// gets to the end.
    pub(super) fn after_wheel(&self, cx: &mut App) {
        let state = self.state.read(cx);
        if self.clamp(state.scroll.offset(), cx) != state.painted {
            cx.stop_propagation();
        }
    }

    /// Shows the bounds that something inside asked for, moving as little as possible.
    /// The areas around this one then do the same.
    fn reveal(&self, focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        let has_focus = focus.contains_focused(window, cx);
        // A request from outside belongs to an area around this one.
        if !has_focus && !selection::is_inside() {
            return;
        }
        let Some(mut target) = window.take_autoscroll() else {
            return;
        };
        let scroll = self.state.read(cx).scroll.clone();
        let (view, current) = (scroll.bounds(), scroll.offset());
        if !has_focus {
            // The focus is on what selects the text, so the position tells where it is.
            let start = view.left() + current.x;
            let content = start..=start + view.size.width + self.limit(Axis::Horizontal, cx);
            let is_here = (view.top()..view.bottom()).contains(&target.center().y)
                && content.contains(&target.left());
            if !is_here {
                return window.request_autoscroll(target);
            }
        }
        let wanted =
            [Axis::Horizontal, Axis::Vertical]
                .into_iter()
                .fold(current, |offset, axis| {
                    offset.apply_along(axis, |value| value + shift_into_view(target, view, axis))
                });
        let next = self.clamp(wanted, cx);
        if next != current {
            scroll.set_offset(next);
            target.origin += next - current;
            // The content already has its place in this frame.
            window.defer(cx, |window, _| window.refresh());
        }
        window.request_autoscroll(target.intersect(&view));
    }

    /// Records what the frame shows and lays the scrollbars over it.
    fn prepaint(&self, window: &mut Window, cx: &mut App) -> Vec<(Bar, Hitbox)> {
        let limits = [Axis::Vertical, Axis::Horizontal].map(|axis| (axis, self.limit(axis, cx)));
        let overflowing = limits.iter().filter(|(_, limit)| *limit > px(0.)).count();
        let (view, offset) = self.state.update(cx, |state, _| {
            state.painted = state.scroll.offset();
            (state.scroll.bounds(), state.painted)
        });
        let overflows = overflowing > 0;
        if self.state.read(cx).overflows != overflows {
            self.state
                .update(cx, |state, _| state.overflows = overflows);
            // Being a stop for Tab is decided before the content has a size.
            window.defer(cx, |window, _| window.refresh());
        }
        limits
            .into_iter()
            .filter_map(|(axis, limit)| Bar::new(axis, view, offset, limit, overflowing > 1))
            .map(|bar| {
                let behavior = HitboxBehavior::BlockMouseExceptScroll;
                let hitbox = window.insert_hitbox(bar.track, behavior);
                (bar, hitbox)
            })
            .collect()
    }

    fn paint_bar(&self, bar: Bar, hitbox: Hitbox, window: &mut Window, cx: &App) {
        let axis = bar.axis;
        let state = self.state.read(cx);
        let active = state.hovered == Some(axis) || state.drag.is_some_and(|d| d.axis == axis);
        let colors = &cx.theme().colors;
        let color = if active { colors.ring } else { colors.border };
        window.paint_quad(fill(bar.thumb, color).corner_radii(px(THUMB / 2.)));

        let press = self.clone();
        let hover = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let is_press = phase.bubble() && event.button == MouseButton::Left;
            if !is_press || !hitbox.is_hovered(window) {
                return;
            }
            window.prevent_default();
            let pointer = event.position.along(axis);
            let start = bar.thumb.origin.along(axis);
            if pointer < start {
                press.scroll_by(axis, -press.page(axis, cx), cx);
            } else if pointer > start + bar.thumb.size.along(axis) {
                press.scroll_by(axis, press.page(axis, cx), cx);
            } else {
                let grab = pointer - start;
                press.set_drag(Some(Drag { axis, grab }), cx);
            }
        });
        let motion = self.clone();
        // On the window, so that a drag goes on outside the scrollbar.
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            motion.set_hovered(axis, hover.is_hovered(window), cx);
            let Some(drag) = motion.drag(axis, cx) else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                // The button was released outside the window.
                return motion.set_drag(None, cx);
            }
            let position = bar.position_at(event.position.along(axis) - drag.grab);
            let current = -motion.state.read(cx).scroll.offset().along(axis);
            motion.scroll_by(axis, position - current, cx);
        });
        let release = self.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && release.drag(axis, cx).is_some() {
                release.set_drag(None, cx);
            }
        });
    }

    fn drag(&self, axis: Axis, cx: &App) -> Option<Drag> {
        self.state.read(cx).drag.filter(|drag| drag.axis == axis)
    }

    fn set_drag(&self, drag: Option<Drag>, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.drag = drag;
            cx.notify();
        });
    }

    fn set_hovered(&self, axis: Axis, hovered: bool, cx: &mut App) {
        if hovered == (self.state.read(cx).hovered == Some(axis)) {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.hovered = hovered.then_some(axis);
            cx.notify();
        });
    }
}

/// Shortest move that shows `target`, or its start when it is longer than `view`.
pub(super) fn shift_into_view(target: Bounds<Pixels>, view: Bounds<Pixels>, axis: Axis) -> Pixels {
    let before = view.origin.along(axis) - target.origin.along(axis);
    let after = target.bottom_right().along(axis) - view.bottom_right().along(axis);
    if before > px(0.) || target.size.along(axis) > view.size.along(axis) {
        before
    } else {
        -after.max(Pixels::ZERO)
    }
}

#[derive(Clone, Copy, Debug)]
struct Bar {
    axis: Axis,
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    limit: Pixels,
}

impl Bar {
    /// Scrollbar of `axis`, unless everything fits. `shared` leaves the corner free for
    /// the other scrollbar.
    fn new(
        axis: Axis,
        view: Bounds<Pixels>,
        offset: Point<Pixels>,
        limit: Pixels,
        shared: bool,
    ) -> Option<Self> {
        if limit <= px(0.) {
            return None;
        }
        let across = axis.invert();
        let corner = if shared { px(BAR) } else { Pixels::ZERO };
        let far_edge = view.bottom_right().along(across);
        let track = Bounds {
            origin: view.origin.apply_along(across, |_| far_edge - px(BAR)),
            size: view
                .size
                .apply_along(across, |_| px(BAR))
                .apply_along(axis, |length| (length - corner).max(Pixels::ZERO)),
        };
        let mut bar = Self {
            axis,
            track,
            thumb: track,
            limit,
        };
        let visible = view.size.along(axis);
        let room = bar.room();
        let length = (room * (visible / (visible + limit)))
            .max(px(MIN_THUMB_LENGTH))
            .min(room);
        let start = (room - length) * (-offset.along(axis) / limit);
        bar.thumb = Bounds {
            origin: track
                .origin
                .apply_along(axis, |origin| origin + px(THUMB_MARGIN) + start)
                .apply_along(across, |_| far_edge - px(THUMB + THUMB_MARGIN)),
            size: track
                .size
                .apply_along(axis, |_| length)
                .apply_along(across, |_| px(THUMB)),
        };
        Some(bar)
    }

    /// Length in which the thumb moves.
    fn room(&self) -> Pixels {
        (self.track.size.along(self.axis) - px(THUMB_MARGIN * 2.)).max(Pixels::ZERO)
    }

    /// How far the content has moved when the thumb starts at `start`.
    fn position_at(&self, start: Pixels) -> Pixels {
        let travel = self.room() - self.thumb.size.along(self.axis);
        let moved = start - self.track.origin.along(self.axis) - px(THUMB_MARGIN);
        self.limit * (moved / travel.max(px(1.))).clamp(0., 1.)
    }
}

pub(super) fn viewport(
    axes: ScrollAxes,
    scroll: &ScrollHandle,
    children: Vec<AnyElement>,
) -> impl IntoElement {
    // GPUI measures only the direct children of a scrolling element, so one child has
    // to grow with everything inside.
    let content = div().children(children);
    let content: Div = match axes {
        ScrollAxes::Vertical => content,
        ScrollAxes::Horizontal | ScrollAxes::Both => content.flex_none().min_w_full(),
    };
    div()
        .id("viewport")
        .flex_auto()
        .min_h_0()
        .track_scroll(scroll)
        .restrict_scroll_to_axis()
        .map(|this| match axes {
            ScrollAxes::Vertical => this.overflow_y_scroll(),
            ScrollAxes::Horizontal => this.flex().overflow_x_scroll(),
            ScrollAxes::Both => this.flex().items_start().overflow_scroll(),
        })
        .child(content)
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scrolling = Scrolling::new(&self.id, self.axes, window, cx);
        if let Some(handle) = &self.handle {
            scrolling.follow(handle, cx);
        }
        let (scroll, overflows) = (scrolling.handle(cx), scrolling.overflows(cx));
        let focus = focus::handle(&self.id, window, cx).tab_stop(overflows);
        let focus_visible = overflows && focus::is_visible(&focus, window);
        let ring = cx.theme().colors.ring.opacity(0.5);
        let radius = self
            .style
            .corner_radii
            .top_left
            .map_or(Pixels::ZERO, |radius: AbsoluteLength| {
                radius.to_pixels(window.rem_size())
            });
        let (keys, wheel) = (scrolling.clone(), scrolling.clone());

        let mut area = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.label)
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0();
        area.style().refine(&self.style);
        area.on_key_down(move |event, _, cx| keys.on_key_down(event, cx))
            // Runs after the viewport has moved, because it is behind it.
            .on_scroll(move |_, _, cx| wheel.after_wheel(cx))
            .map(selection::start_from)
            .child(viewport(self.axes, &scroll, self.children))
            .child(scrolling.bars(&focus))
            // After the canvas, which would take its own request.
            .map(|this| focus::track(this, &focus, cx))
            .when(focus_visible, |this| this.child(focus::ring(ring, radius)))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, size,
    };

    use super::*;
    use crate::{
        Button, Checkbox, Dialog, Input, RadioGroup, Select, Slider, Toggle,
        components::testing::{draw, measure, press},
    };

    const VIEW: f32 = 100.;

    /// Opens an area of 100 by 100 over a square of `content`.
    fn open(cx: &mut TestAppContext, axes: ScrollAxes, content: f32) -> &mut VisualTestContext {
        draw(cx, move || {
            ScrollArea::new("area", "Area")
                .axes(axes)
                .size(px(VIEW))
                .child(square("content", content))
        })
    }

    fn square(selector: &'static str, side: f32) -> Div {
        div()
            .debug_selector(move || selector.into())
            .size(px(side))
            .flex_none()
    }

    /// How far the content is from its start.
    fn scrolled(cx: &mut VisualTestContext) -> (f32, f32) {
        let area = cx.debug_bounds("subject").unwrap();
        let content = cx.debug_bounds("content").unwrap();
        let moved = area.origin - content.origin;
        (f32::from(moved.x).round(), f32::from(moved.y).round())
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn wheel(cx: &mut VisualTestContext, position: Point<Pixels>, x: f32, y: f32) {
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(at(x, y)),
            ..Default::default()
        });
    }

    #[gpui::test]
    fn keys_scroll_a_vertical_area(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Vertical, 400.);
        assert_eq!(measure(cx), (VIEW, VIEW));
        press(cx, "tab");
        for (key, expected) in [
            ("down", 40.),
            ("pagedown", 130.),
            ("up", 90.),
            ("pageup", 0.),
            ("up", 0.),
            ("end", 300.),
            ("down", 300.),
            ("right", 300.),
            ("a", 300.),
            ("ctrl-home", 300.),
            ("home", 0.),
        ] {
            press(cx, key);
            assert_eq!(scrolled(cx), (0., expected), "{key}");
        }
    }

    #[gpui::test]
    fn keys_scroll_a_horizontal_area(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Horizontal, 400.);
        press(cx, "tab");
        for (key, expected) in [
            ("right", 40.),
            ("down", 40.),
            ("pagedown", 130.),
            ("left", 90.),
            ("end", 300.),
            ("home", 0.),
        ] {
            press(cx, key);
            assert_eq!(scrolled(cx), (expected, 0.), "{key}");
        }
    }

    #[gpui::test]
    fn keys_scroll_in_both_directions(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Both, 400.);
        press(cx, "tab right end");
        assert_eq!(scrolled(cx), (40., 300.));
    }

    #[gpui::test]
    fn an_area_where_everything_fits_does_not_react(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Both, 80.);
        press(cx, "tab down right");
        cx.simulate_click(at(95., 95.), Modifiers::default());
        wheel(cx, at(50., 50.), 0., -50.);
        assert_eq!(scrolled(cx), (0., 0.));
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
            assert!(window.focused(cx).is_none(), "not a stop for Tab");
        });
    }

    #[gpui::test]
    fn grows_up_to_its_largest_height(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .flex()
                .flex_col()
                .child(
                    ScrollArea::new("short", "Short")
                        .max_h(px(VIEW))
                        .child(square("small", 60.)),
                )
                .child(
                    ScrollArea::new("long", "Long")
                        .max_h(px(VIEW))
                        .child(square("large", 150.)),
                )
        });
        assert_eq!(measure(cx), (150., 60. + VIEW));
    }

    #[gpui::test]
    fn a_child_uses_the_key_first(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ScrollArea::new("area", "Area").size(px(VIEW)).child(
                square("content", 400.)
                    .child(
                        Slider::new("volume", "Volume")
                            .value(50.)
                            .on_change(|_, _, _| {}),
                    )
                    .child(Button::new("save", "Save")),
            )
        });
        press(cx, "tab tab down");
        assert_eq!(scrolled(cx), (0., 0.), "the slider takes it");
        press(cx, "tab down");
        assert_eq!(scrolled(cx), (0., 40.), "the button leaves it");
    }

    fn button(name: &'static str) -> impl IntoElement {
        div().child(Button::new(name, name))
    }

    /// Ten buttons of 32px, each in a row of 100px.
    fn rows() -> impl Iterator<Item = Div> {
        const NAMES: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
        NAMES
            .into_iter()
            .map(|name| div().h(px(100.)).flex_none().child(button(name)))
    }

    #[gpui::test]
    fn tab_scrolls_just_enough_to_show_the_control(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ScrollArea::new("area", "Area")
                .size(px(VIEW))
                .child(square("content", 1000.).children(rows()))
        });
        press(cx, "tab tab");
        assert_eq!(scrolled(cx), (0., 0.), "already visible");
        // The ring takes 4px, less the border, on each side.
        let ring = 3.;
        press(cx, "tab");
        assert_eq!(scrolled(cx).1, 100. + 32. + ring - VIEW);
        press(cx, "tab");
        assert_eq!(scrolled(cx).1, 200. + 32. + ring - VIEW);
        press(cx, "shift-tab");
        assert_eq!(scrolled(cx).1, 100. - ring);

        wheel(cx, at(50., 50.), 0., -500.);
        assert_eq!(scrolled(cx).1, 597., "stays where the user leaves it");
        press(cx, "down");
        assert_eq!(scrolled(cx).1, 637.);
    }

    #[gpui::test]
    fn tab_shows_a_control_through_nested_areas(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ScrollArea::new("outer", "Outer").size(px(VIEW)).child(
                square("content", 1000.)
                    .child(button("first"))
                    .child(div().h(px(268.)))
                    .child(
                        ScrollArea::new("inner", "Inner")
                            .axes(ScrollAxes::Horizontal)
                            .size(px(80.))
                            .child(
                                div()
                                    .flex()
                                    .child(div().w(px(300.)).h(px(20.)).flex_none())
                                    .child(button("last")),
                            ),
                    ),
            )
        });
        press(cx, "tab tab");
        assert_eq!(scrolled(cx).1, 0., "the inner area leaves the button alone");
        press(cx, "tab");
        // The ring of an area without border starts 1px further out.
        assert_eq!(
            scrolled(cx).1,
            300. + 80. + 4. - VIEW,
            "the inner area itself"
        );
        press(cx, "home tab");
        assert!(scrolled(cx).1 <= 300. && scrolled(cx).1 >= 300. + 35. - VIEW);
    }

    #[gpui::test]
    fn every_control_can_be_revealed(cx: &mut TestAppContext) {
        let controls: [fn() -> AnyElement; 6] = [
            || Button::new("a", "A").into_any_element(),
            || Checkbox::new("a", "A").into_any_element(),
            || Slider::new("a", "A").into_any_element(),
            || Select::new("a", "A").into_any_element(),
            || Toggle::new("a", "A").into_any_element(),
            || RadioGroup::new("a", "A").options(["A"]).into_any_element(),
        ];
        for (index, build) in controls.into_iter().enumerate() {
            let cx = draw(cx, move || below_the_fold(build()));
            press(cx, "tab tab");
            assert!(scrolled(cx).1 > 200., "control {index}");
        }
    }

    fn below_the_fold(control: impl IntoElement) -> ScrollArea {
        ScrollArea::new("area", "Area").size(px(VIEW)).child(
            square("content", 400.)
                .child(div().h(px(300.)))
                .child(control),
        )
    }

    #[gpui::test]
    fn tab_shows_a_field_inside_a_dialog(cx: &mut TestAppContext) {
        let input = cx.update(|cx| cx.new(|cx| Input::new("Name", cx)));
        let cx = draw(cx, move || {
            Dialog::new("dialog", "Dialog")
                .open(true)
                .child(below_the_fold(input.clone()))
        });
        let top = |cx: &mut VisualTestContext| cx.debug_bounds("content").unwrap().top();
        // The dialog opens on the field. Back to the area and to its start.
        press(cx, "shift-tab home");
        let start = top(cx);
        press(cx, "tab");
        assert!(start - top(cx) > px(200.));
    }

    #[gpui::test]
    fn the_arrows_of_a_group_show_the_option(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ScrollArea::new("area", "Area").size(px(VIEW)).child(
                square("content", 400.).child(
                    RadioGroup::new("plan", "Plan")
                        .options((0..10).map(|index| format!("Plan {index}"))),
                ),
            )
        });
        press(cx, "tab tab up");
        assert!(scrolled(cx).1 > 100.);
    }

    #[test]
    fn shows_the_start_of_what_is_larger_than_the_view() {
        let view = Bounds::new(at(0., 100.), size(px(50.), px(100.)));
        let shift = |top: f32, height: f32| {
            let target = Bounds::new(at(0., top), size(px(10.), px(height)));
            f32::from(shift_into_view(target, view, Axis::Vertical))
        };
        assert_eq!(shift(120., 20.), 0.);
        assert_eq!(shift(80., 20.), 20.);
        assert_eq!(shift(190., 20.), -10.);
        assert_eq!(shift(150., 200.), -50.);
        assert_eq!(shift(50., 200.), 50.);
    }

    #[gpui::test]
    fn dragging_the_thumb_goes_on_outside(cx: &mut TestAppContext) {
        for (axes, across) in [
            (ScrollAxes::Vertical, false),
            (ScrollAxes::Horizontal, true),
        ] {
            let cx = open(cx, axes, 400.);
            let along = |main, other| {
                if across {
                    at(main, other)
                } else {
                    at(other, main)
                }
            };
            let expected = |value| if across { (value, 0.) } else { (0., value) };
            // The thumb takes a quarter of the 98px, so it travels 73.5px.
            let start = along(10., 95.);
            cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
            assert_eq!(scrolled(cx), (0., 0.), "a press does not move the thumb");

            let half = along(10. + 73.5 / 2., 300.);
            cx.simulate_mouse_move(half, MouseButton::Left, Modifiers::default());
            assert_eq!(scrolled(cx), expected(150.));
            let beyond = along(900., 300.);
            cx.simulate_mouse_move(beyond, MouseButton::Left, Modifiers::default());
            assert_eq!(scrolled(cx), expected(300.));

            cx.simulate_mouse_up(beyond, MouseButton::Left, Modifiers::default());
            cx.simulate_mouse_move(start, None, Modifiers::default());
            assert_eq!(scrolled(cx), expected(300.));
        }
    }

    #[gpui::test]
    fn a_release_outside_the_window_ends_the_drag(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Vertical, 400.);
        cx.simulate_mouse_down(at(95., 10.), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(at(95., 50.), None, Modifiers::default());
        cx.simulate_mouse_move(at(95., 50.), MouseButton::Left, Modifiers::default());
        assert_eq!(scrolled(cx), (0., 0.));
    }

    #[gpui::test]
    fn a_click_on_the_track_moves_by_a_page(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Both, 400.);
        for (position, expected) in [
            (at(95., 85.), (0., 90.)),
            (at(85., 95.), (90., 90.)),
            (at(95., 2.), (90., 0.)),
            (at(2., 95.), (0., 0.)),
        ] {
            cx.simulate_click(position, Modifiers::default());
            assert_eq!(scrolled(cx), expected);
        }
        cx.simulate_mouse_down(at(95., 85.), MouseButton::Right, Modifiers::default());
        cx.simulate_click(at(95., 95.), Modifiers::default());
        assert_eq!(
            scrolled(cx),
            (0., 0.),
            "neither the right button nor the corner"
        );
    }

    #[gpui::test]
    fn the_scrollbar_covers_the_content(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ScrollArea::new("area", "Area").size(px(VIEW)).child(
                square("content", 400.)
                    .id("below")
                    .on_click(|_, _, _| panic!("clicked through")),
            )
        });
        cx.simulate_click(at(95., 85.), Modifiers::default());
        assert_eq!(scrolled(cx), (0., 90.));
    }

    #[gpui::test]
    fn the_wheel_leaves_to_the_outer_area_at_the_end(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ScrollArea::new("outer", "Outer").size(px(VIEW)).child(
                square("content", 400.).child(
                    ScrollArea::new("inner", "Inner")
                        .size(px(80.))
                        .child(square("nested", 100.)),
                ),
            )
        });
        let nested = |cx: &mut VisualTestContext| {
            let [content, nested] =
                ["content", "nested"].map(|name| cx.debug_bounds(name).unwrap());
            f32::from(content.top() - nested.top())
        };
        let pointer = at(20., 20.);
        wheel(cx, pointer, 0., -30.);
        assert_eq!((nested(cx), scrolled(cx).1), (20., 0.));
        wheel(cx, pointer, 0., -30.);
        assert_eq!((nested(cx), scrolled(cx).1), (20., 30.));
    }

    #[gpui::test]
    fn the_wheel_only_moves_along_the_axes(cx: &mut TestAppContext) {
        let cx = open(cx, ScrollAxes::Horizontal, 400.);
        wheel(cx, at(50., 50.), 0., -30.);
        assert_eq!(scrolled(cx), (0., 0.));
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        wheel(cx, at(50., 50.), -30., 0.);
        assert_eq!(scrolled(cx), (30., 0.));
    }

    #[test]
    fn the_thumb_shows_how_much_is_visible_and_where() {
        let view = Bounds::new(at(10., 20.), size(px(202.), px(102.)));
        let vertical = |offset: f32, limit: f32, shared| {
            Bar::new(Axis::Vertical, view, at(0., -offset), px(limit), shared)
        };
        assert!(vertical(0., 0., false).is_none());

        let half = vertical(102., 102., false).unwrap();
        assert_eq!(
            half.track,
            Bounds::new(at(202., 20.), size(px(10.), px(102.)))
        );
        assert_eq!(
            half.thumb,
            Bounds::new(at(204., 71.), size(px(7.), px(50.)))
        );
        assert_eq!(half.position_at(px(46.)), px(51.));

        let long = vertical(0., 100_000., false).unwrap();
        assert_eq!(long.thumb.size.height, px(MIN_THUMB_LENGTH));
        assert_eq!(vertical(0., 1., true).unwrap().track.size.height, px(92.));

        let tiny = Bounds::new(at(0., 0.), size(px(5.), px(5.)));
        let bar = Bar::new(Axis::Horizontal, tiny, at(0., 0.), px(50.), true).unwrap();
        assert_eq!(bar.thumb.size.width, px(0.));
        assert_eq!(bar.position_at(px(-10.)), px(0.));
    }
}
