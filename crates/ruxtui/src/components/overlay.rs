//! Base of everything that floats next to a trigger.
//!
//! [`trigger`] wraps the control and measures it. While open, add a [`popup`] with a
//! [`surface`] as the last child of that wrapper. The popup goes to the preferred side,
//! moves to the other one when it does not fit, stays in the window, paints above
//! dialogs and reports presses outside it. [`attach`] and [`appear`] are the same
//! layer and fade without the dismissal, for hints that follow the pointer.

use std::time::Duration;

use gpui::{
    Anchor, Anchored, AnchoredPositionMode, Animation, AnimationExt as _, AnyElement, App, Bounds,
    BoxShadow, DispatchPhase, Div, ElementId, Entity, HitboxBehavior, IntoElement, MouseDownEvent,
    Pixels, Point, Styled, Window, anchored, black, canvas, deferred, div, point, prelude::*, px,
};

use crate::{
    ActiveTheme,
    tokens::{TextToken as _, text},
};

/// Paint order of floating layers. A select or tooltip inside a dialog has to
/// appear above it.
pub(crate) const DIALOG_LAYER: usize = 1;
pub(crate) const POPUP_LAYER: usize = 2;
pub(crate) const TOOLTIP_LAYER: usize = 3;
pub(crate) const TOAST_LAYER: usize = 4;

/// Key context of the layers that keep the keyboard while they have the focus.
pub(crate) const KEY_CONTEXT: &str = "RuxtuiLayer";

const GAP: f32 = 4.;
const WINDOW_MARGIN: f32 = 8.;

/// Side of the trigger where a floating element opens, or edge of the window that a
/// [`Sheet`](super::Sheet) comes from. A floating element moves to the opposite side when
/// it does not fit in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// Above the trigger, or the top edge.
    Top,
    /// To the right of the trigger, or the right edge.
    Right,
    /// Below the trigger, or the bottom edge.
    #[default]
    Bottom,
    /// To the left of the trigger, or the left edge.
    Left,
}

/// Which edges of a floating element and its trigger line up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// The left edges, or the top edges when it opens to the side.
    Start,
    /// The centers.
    #[default]
    Center,
    /// The right edges, or the bottom edges when it opens to the side.
    End,
}

/// Where a layer goes relative to its trigger.
#[derive(Clone, Copy)]
pub(crate) struct Placement {
    pub side: Side,
    pub align: Align,
    /// Distance to the trigger.
    pub gap: Pixels,
    /// Distance kept from the window edge by a layer pushed back into the window.
    pub margin: Pixels,
}

impl Placement {
    pub fn new(side: Side, align: Align) -> Self {
        Self {
            side,
            align,
            gap: px(GAP),
            margin: px(WINDOW_MARGIN),
        }
    }

    /// Height of the tallest layer that fits without covering the trigger.
    pub fn room(&self, trigger: Bounds<Pixels>, window_height: Pixels) -> Pixels {
        match self.side {
            Side::Top | Side::Bottom => {
                trigger.top().max(window_height - trigger.bottom()) - self.gap - self.margin
            }
            Side::Left | Side::Right => window_height - self.margin * 2.,
        }
    }

    /// Corner of the trigger, and the corner of the layer that goes on it.
    fn corners(&self) -> (Anchor, Anchor) {
        let top = match self.align {
            Align::Start => Anchor::TopLeft,
            Align::Center => Anchor::TopCenter,
            Align::End => Anchor::TopRight,
        };
        let bottom = match self.align {
            Align::Start => Anchor::BottomLeft,
            Align::Center => Anchor::BottomCenter,
            Align::End => Anchor::BottomRight,
        };
        let left = match self.align {
            Align::Start => Anchor::TopLeft,
            Align::Center => Anchor::LeftCenter,
            Align::End => Anchor::BottomLeft,
        };
        let right = match self.align {
            Align::Start => Anchor::TopRight,
            Align::Center => Anchor::RightCenter,
            Align::End => Anchor::BottomRight,
        };
        match self.side {
            Side::Top => (top, bottom),
            Side::Right => (right, left),
            Side::Bottom => (bottom, top),
            Side::Left => (left, right),
        }
    }

    fn offset(&self) -> Point<Pixels> {
        match self.side {
            Side::Top => point(px(0.), -self.gap),
            Side::Right => point(self.gap, px(0.)),
            Side::Bottom => point(px(0.), self.gap),
            Side::Left => point(-self.gap, px(0.)),
        }
    }

    /// The target is relative to the wrapper, so the layer follows it in the same frame.
    fn position(&self, trigger: Bounds<Pixels>, content: impl IntoElement) -> Anchored {
        let (corner, anchor) = self.corners();
        anchored()
            .position_mode(AnchoredPositionMode::Local)
            .anchor(anchor)
            .attach(Bounds::new(Point::default(), trigger.size), corner)
            .offset(self.offset())
            .snap_to_window_with_margin(self.margin)
            .child(content)
    }
}

fn trigger_state(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Bounds<Pixels>> {
    window.use_keyed_state((id.clone(), "trigger"), cx, |_, _| Bounds::default())
}

/// The bounds that [`trigger`] returns, for a layer that goes inside the trigger itself.
pub(crate) fn trigger_bounds(id: &ElementId, window: &mut Window, cx: &mut App) -> Bounds<Pixels> {
    *trigger_state(id, window, cx).read(cx)
}

/// Wraps the elements a layer is attached to. Returns the wrapper, which the layer goes
/// into, and the bounds the elements had in the last frame, in window coordinates.
pub(crate) fn trigger(
    id: &ElementId,
    elements: impl IntoIterator<Item = AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> (Div, Bounds<Pixels>) {
    let state = trigger_state(id, window, cx);
    let bounds = *state.read(cx);
    let elements: Vec<_> = elements.into_iter().collect();
    let count = elements.len();
    let wrapper = div()
        .relative()
        .on_children_prepainted(move |children, _, cx| {
            // The layer comes after the elements and does not count.
            if let Some(bounds) = children.into_iter().take(count).reduce(|a, b| a.union(&b)) {
                state.update(cx, |state, _| *state = bounds);
            }
        })
        .children(elements);
    (wrapper, bounds)
}

/// Floats `content` next to the trigger. Goes inside the wrapper made by [`trigger`], or
/// inside any positioned element, with the size of `trigger` as the size of the target.
pub(crate) fn attach(
    trigger: Bounds<Pixels>,
    placement: Placement,
    layer: usize,
    content: impl IntoElement,
) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .child(deferred(placement.position(trigger, content)).with_priority(layer))
}

/// [`attach`] for content that opens on demand: it fades in, and `on_press_outside` runs
/// when the mouse is pressed anywhere but on the trigger, on the content, or on a layer
/// that the content opened.
pub(crate) fn popup(
    trigger: Bounds<Pixels>,
    placement: Placement,
    on_press_outside: impl Fn(&mut Window, &mut App) + 'static,
    content: impl IntoElement + Styled + 'static,
) -> Div {
    // Every surface blocks what is behind it, so this hitbox, painted right behind the
    // content, is only hovered when no surface above it is.
    let outside = canvas(
        |_, window, _| {
            let window_bounds = Bounds::new(Point::default(), window.viewport_size());
            window.insert_hitbox(window_bounds, HitboxBehavior::Normal)
        },
        move |bounds, hitbox, window, _| {
            // The measured position is one frame old, which matters after a scroll.
            let trigger = Bounds::new(bounds.origin, trigger.size);
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && hitbox.is_hovered(window)
                    && !trigger.contains(&event.position)
                {
                    on_press_outside(window, cx);
                }
            });
        },
    );
    let layer = div()
        .child(outside.absolute())
        .child(placement.position(trigger, appear(content)));
    div()
        .absolute()
        .top_0()
        .left_0()
        .child(deferred(layer).with_priority(POPUP_LAYER))
}

/// Floating surface without padding or size.
pub(crate) fn surface(cx: &App) -> Div {
    panel(cx).key_context(KEY_CONTEXT).occlude()
}

/// The look of a [`surface`] that lets the pointer through.
pub(crate) fn panel(cx: &App) -> Div {
    let theme = cx.theme();
    let shadow = |y: f32, blur: f32, spread: f32| BoxShadow {
        color: black().opacity(0.1),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    div()
        .flex()
        .flex_col()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.colors.border)
        .bg(theme.colors.popover)
        .shadow(vec![shadow(4., 6., -1.), shadow(2., 4., -2.)])
        .text_color(theme.colors.popover_foreground)
        .text_token(text::BASE)
}

pub(crate) fn fade_in() -> Animation {
    Animation::new(Duration::from_millis(100)).with_easing(gpui::ease_out_quint())
}

/// Fades `content` in when it enters the tree.
pub(crate) fn appear(content: impl IntoElement + Styled + 'static) -> impl IntoElement {
    content.with_animation("fade", fade_in(), |this, progress| this.opacity(progress))
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, size};

    use super::*;
    use crate::{app_root, components::testing::click};

    struct Page {
        /// Position of the trigger, which is 100px by 20px.
        at: (f32, f32),
        placement: Placement,
        presses_outside: Rc<Cell<usize>>,
    }

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let button = div()
                .w(px(100.))
                .h(px(20.))
                .debug_selector(|| "trigger".into())
                .into_any_element();
            let (wrapper, trigger) = trigger(&"trigger".into(), [button], window, cx);
            let presses = self.presses_outside.clone();
            let inner = attach(
                Bounds::default(),
                Placement::new(Side::Right, Align::Start),
                POPUP_LAYER,
                surface(cx).size(px(60.)).debug_selector(|| "nested".into()),
            );
            let content = surface(cx)
                .w(px(200.))
                .h(px(100.))
                .debug_selector(|| "layer".into())
                .child(div().absolute().top(px(90.)).left(px(190.)).child(inner));
            app_root(cx).child(
                div()
                    .absolute()
                    .left(px(self.at.0))
                    .top(px(self.at.1))
                    .child(wrapper.child(popup(
                        trigger,
                        self.placement,
                        move |_, _| presses.set(presses.get() + 1),
                        content,
                    ))),
            )
        }
    }

    fn page(
        cx: &mut TestAppContext,
        at: (f32, f32),
        side: Side,
        align: Align,
    ) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let presses = Rc::new(Cell::new(0));
        let presses_outside = presses.clone();
        let (page, cx) = cx.add_window_view(|_, _| Page {
            at,
            placement: Placement::new(side, align),
            presses_outside,
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        (presses, cx)
    }

    fn origin(cx: &mut VisualTestContext) -> (f32, f32) {
        let origin = cx.debug_bounds("layer").expect("painted").origin;
        (origin.x.into(), origin.y.into())
    }

    #[gpui::test]
    fn opens_on_every_side_and_alignment(cx: &mut TestAppContext) {
        for (side, align, expected) in [
            (Side::Bottom, Align::Start, (300., 324.)),
            (Side::Bottom, Align::Center, (250., 324.)),
            (Side::Bottom, Align::End, (200., 324.)),
            (Side::Top, Align::Start, (300., 196.)),
            (Side::Top, Align::Center, (250., 196.)),
            (Side::Top, Align::End, (200., 196.)),
            (Side::Right, Align::Start, (404., 300.)),
            (Side::Right, Align::Center, (404., 260.)),
            (Side::Right, Align::End, (404., 220.)),
            (Side::Left, Align::Start, (96., 300.)),
            (Side::Left, Align::Center, (96., 260.)),
            (Side::Left, Align::End, (96., 220.)),
        ] {
            let (_, cx) = page(cx, (300., 300.), side, align);
            assert_eq!(origin(cx), expected, "{side:?} {align:?}");
        }
    }

    #[gpui::test]
    fn flips_and_stays_in_the_window(cx: &mut TestAppContext) {
        for (at, side, align, expected) in [
            ((300., 550.), Side::Bottom, Align::Start, (300., 446.)),
            ((300., 20.), Side::Top, Align::Start, (300., 44.)),
            ((650., 300.), Side::Right, Align::Start, (446., 300.)),
            ((20., 300.), Side::Left, Align::Start, (124., 300.)),
            // Slides along the trigger instead of leaving the window.
            ((680., 300.), Side::Bottom, Align::Start, (592., 324.)),
            ((10., 300.), Side::Bottom, Align::End, (8., 324.)),
        ] {
            let (_, cx) = page(cx, at, side, align);
            assert_eq!(origin(cx), expected, "{at:?} {side:?}");
        }
    }

    #[gpui::test]
    fn reports_presses_outside_only(cx: &mut TestAppContext) {
        let (presses, cx) = page(cx, (300., 300.), Side::Bottom, Align::Start);
        for inside in ["trigger", "layer", "nested"] {
            click(cx, inside);
            assert_eq!(presses.get(), 0, "{inside}");
        }
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
        assert_eq!(presses.get(), 1);
    }

    #[gpui::test]
    fn follows_a_trigger_that_moves(cx: &mut TestAppContext) {
        let (presses, cx) = page(cx, (300., 300.), Side::Bottom, Align::Start);
        let page = cx.update(|window, _| window.root::<Page>().flatten().unwrap());
        page.update(cx, |page, cx| {
            page.at = (300., 100.);
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(origin(cx), (300., 124.));
        click(cx, "trigger");
        assert_eq!(presses.get(), 0);
    }

    #[test]
    fn room_is_measured_on_the_side_it_opens() {
        let trigger = Bounds::new(point(px(0.), px(100.)), size(px(50.), px(20.)));
        let room = |side| Placement::new(side, Align::Start).room(trigger, px(300.));
        assert_eq!(room(Side::Bottom), px(168.));
        assert_eq!(room(Side::Top), px(168.));
        assert_eq!(room(Side::Right), px(284.));
        assert_eq!(room(Side::Left), px(284.));
    }
}
