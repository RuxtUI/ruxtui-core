use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, FocusHandle, Global, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, WeakFocusHandle, Window,
};

pub(crate) const DURATION: Duration = Duration::from_millis(100);

type Stopwatch = Box<dyn Fn(&App) -> Duration>;

struct State {
    open: bool,
    duration: Duration,
    from: f32,
    elapsed: Stopwatch,
    leaving: bool,
}

/// Panels that Tab has to skip.
#[derive(Default)]
struct Skipped(Vec<WeakFocusHandle>);

impl Global for Skipped {}

/// Keeps Tab out of `panel` for as long as its handle lives. Call it once.
pub(crate) fn skip(panel: &FocusHandle, cx: &mut App) {
    let panels = &mut cx.default_global::<Skipped>().0;
    panels.retain(|other| other.upgrade().is_some());
    panels.push(panel.downgrade());
}

/// An element that enters and leaves with an animation.
pub(crate) struct Presence {
    /// How far in it is: 0 is gone and 1 is fully there.
    pub shown: f32,
    leaving: bool,
}

/// Follows `open` and returns `None` once the element can leave the tree. Call it on
/// every render, with the same `duration` and with the focus handle that contains the
/// controls of the element.
pub(crate) fn follow(
    duration: Duration,
    id: &ElementId,
    panel: &FocusHandle,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Presence> {
    let state = window.use_keyed_state(id.clone(), cx, |_, cx| State {
        open: false,
        duration,
        from: 0.,
        elapsed: start(cx),
        leaving: false,
    });
    let (shown, leaving, changed) = state.update(cx, |state, cx| {
        let shown = state.turn(open, cx);
        let leaving = !open && shown > 0.;
        let changed = std::mem::replace(&mut state.leaving, leaving) != leaving;
        (shown, leaving, changed)
    });
    if changed {
        cx.default_global::<Skipped>()
            .0
            .retain(|other| other != panel);
        if leaving {
            skip(panel, cx);
        }
    }
    if leaving || (open && shown < 1.) {
        window.request_animation_frame();
    }
    (open || leaving).then_some(Presence { shown, leaving })
}

/// Follows `open` for an element that stays in the tree and only changes its size.
/// Returns 0 when closed and 1 when open. It does not animate the first time.
pub(crate) fn progress(
    duration: Duration,
    id: &ElementId,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = f32::from(open);
    let state = window.use_keyed_state((id.clone(), "progress"), cx, |_, cx| State {
        open,
        duration,
        from: target,
        elapsed: start(cx),
        leaving: false,
    });
    let shown = state.update(cx, |state, cx| state.turn(open, cx));
    if shown != target {
        window.request_animation_frame();
    }
    shown
}

struct Glide {
    target: f32,
    from: f32,
    elapsed: Stopwatch,
}

/// Follows a number and returns where it is on the way to `target`. It does not animate
/// the first time, nor with `jump`.
pub(crate) fn glide(
    duration: Duration,
    id: &ElementId,
    target: f32,
    jump: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let state = window.use_keyed_state((id.clone(), "glide"), cx, |_, cx| Glide {
        target,
        from: target,
        elapsed: start(cx),
    });
    let value = state.update(cx, |state, cx| {
        let value = |state: &Glide| {
            let progress = (state.elapsed)(cx).as_secs_f32() / duration.as_secs_f32();
            if cx.reduce_motion() || progress >= 1. {
                return state.target;
            }
            let eased = gpui::ease_out_quint()(progress);
            state.from + (state.target - state.from) * eased
        };
        if jump {
            state.from = target;
            state.target = target;
        } else if state.target != target {
            // Starts from where it is, so changing direction halfway does not jump.
            state.from = value(state);
            state.target = target;
            state.elapsed = start(cx);
        }
        value(state)
    });
    if value != target {
        window.request_animation_frame();
    }
    value
}

/// `Instant` is another type on the web and GPUI does not export it, hence the closure.
fn start(cx: &App) -> Stopwatch {
    let start = cx.background_executor().now();
    Box::new(move |cx| cx.background_executor().now() - start)
}

impl State {
    fn turn(&mut self, open: bool, cx: &App) -> f32 {
        if self.open != open {
            // Starts from where it is, so changing direction halfway does not jump.
            self.from = self.shown(cx);
            self.open = open;
            self.elapsed = start(cx);
        }
        self.shown(cx)
    }

    fn shown(&self, cx: &App) -> f32 {
        let target = if self.open { 1. } else { 0. };
        if cx.reduce_motion() {
            return target;
        }
        let progress = (self.elapsed)(cx).as_secs_f32() / self.duration.as_secs_f32();
        if progress >= 1. {
            return target;
        }
        let eased = gpui::ease_out_quint()(progress);
        self.from + (target - self.from) * eased
    }
}

impl Presence {
    /// Wraps the element so that the pointer goes through it while it leaves.
    pub(crate) fn wrap(&self, child: impl IntoElement) -> AnyElement {
        let child = child.into_any_element();
        if self.leaving {
            ClickThrough(child).into_any_element()
        } else {
            child
        }
    }
}

/// Moves focus with `step`, skipping the panels passed to [`skip`] and those that are leaving.
pub(crate) fn step_focus(step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
    let skipped_panels: Vec<_> = cx
        .try_global::<Skipped>()
        .map(|panels| {
            panels
                .0
                .iter()
                .filter_map(WeakFocusHandle::upgrade)
                .collect()
        })
        .unwrap_or_default();
    let mut first_skipped = None;
    loop {
        step(window, cx);
        if !skipped_panels
            .iter()
            .any(|panel| panel.contains_focused(window, cx))
        {
            return;
        }
        let skipped = window.focused(cx);
        if skipped == first_skipped {
            window.blur(cx);
            return;
        }
        first_skipped = first_skipped.or(skipped);
    }
}

/// Paints its child but leaves it out of hit testing: GPUI clips the areas that take
/// the pointer to the mask in effect during prepaint.
struct ClickThrough(AnyElement);

impl Element for ClickThrough {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let nothing = ContentMask {
            bounds: Bounds::default(),
        };
        window.with_content_mask(Some(nothing), |window| self.0.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    use gpui::{
        Empty, InteractiveElement as _, ParentElement as _, Styled as _, TestAppContext,
        VisualTestContext, div, px,
    };

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press, wait},
    };

    type Shown = Rc<RefCell<Vec<Option<f32>>>>;

    #[derive(gpui::IntoElement)]
    struct Panel {
        open: bool,
        shown: Shown,
        clicks: Rc<Cell<usize>>,
    }

    impl gpui::RenderOnce for Panel {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let id = ElementId::from("panel");
            let focus = crate::components::focus::handle(&id, window, cx).tab_stop(false);
            let presence = follow(DURATION, &id, &focus, self.open, window, cx);
            self.shown
                .borrow_mut()
                .push(presence.as_ref().map(|presence| presence.shown));
            let Some(presence) = presence else {
                return Empty.into_any_element();
            };
            let clicks = self.clicks;
            presence.wrap(
                div()
                    .id(id)
                    .debug_selector(|| "panel".into())
                    .track_focus(&focus)
                    .size(px(100.))
                    .child(
                        Button::new("inside", "Inside")
                            .size_full()
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    ),
            )
        }
    }

    struct Setup {
        open: Rc<Cell<bool>>,
        shown: Shown,
        clicks: Rc<Cell<usize>>,
    }

    impl Setup {
        fn set_open(&self, open: bool, cx: &mut VisualTestContext) {
            self.open.set(open);
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }

        fn last(&self) -> Option<f32> {
            *self.shown.borrow().last().unwrap()
        }
    }

    fn setup(cx: &mut TestAppContext) -> (Setup, &mut VisualTestContext) {
        let setup = Setup {
            open: Rc::default(),
            shown: Rc::default(),
            clicks: Rc::default(),
        };
        let (open, shown, clicks) = (
            setup.open.clone(),
            setup.shown.clone(),
            setup.clicks.clone(),
        );
        let cx = draw(cx, move || Panel {
            open: open.get(),
            shown: shown.clone(),
            clicks: clicks.clone(),
        });
        (setup, cx)
    }

    #[gpui::test]
    fn enters_and_leaves_gradually(cx: &mut TestAppContext) {
        let (panel, cx) = setup(cx);
        assert_eq!(panel.last(), None);

        panel.set_open(true, cx);
        assert!(panel.last().unwrap() < 0.5);
        wait(cx, 20);
        let halfway = panel.last().unwrap();
        assert!(halfway > 0.5 && halfway < 1., "{halfway}");
        wait(cx, 100);
        assert_eq!(panel.last(), Some(1.));

        panel.set_open(false, cx);
        assert!(panel.last().unwrap() > 0.5);
        wait(cx, 20);
        let halfway = panel.last().unwrap();
        assert!(halfway > 0. && halfway < 0.5, "{halfway}");
        wait(cx, 100);
        assert_eq!(panel.last(), None);

        let renders = panel.shown.borrow().len();
        wait(cx, 100);
        assert_eq!(panel.shown.borrow().len(), renders, "it stops drawing");
    }

    #[gpui::test]
    fn changes_direction_from_where_it_is(cx: &mut TestAppContext) {
        let (panel, cx) = setup(cx);
        panel.set_open(true, cx);
        wait(cx, 100);
        panel.set_open(false, cx);
        wait(cx, 20);
        let before = panel.last().unwrap();
        panel.set_open(true, cx);
        let after = panel.last().unwrap();
        assert!((after - before).abs() < 0.1, "{before} to {after}");
        wait(cx, 100);
        assert_eq!(panel.last(), Some(1.));
        click(cx, "panel");
        press(cx, "tab enter");
        assert_eq!(panel.clicks.get(), 2, "it works again");
    }

    #[gpui::test]
    fn takes_no_clicks_and_no_focus_while_leaving(cx: &mut TestAppContext) {
        let (panel, cx) = setup(cx);
        panel.set_open(true, cx);
        wait(cx, 100);
        click(cx, "panel");
        cx.update(|window, cx| window.blur(cx));
        assert_eq!(panel.clicks.get(), 1);

        panel.set_open(false, cx);
        click(cx, "panel");
        press(cx, "tab enter shift-tab enter");
        assert!(panel.last().is_some(), "still on screen");
        assert_eq!(panel.clicks.get(), 1);
        assert!(cx.update(|window, cx| window.focused(cx)).is_none());
    }

    #[gpui::test]
    fn does_not_animate_with_reduced_motion(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (panel, cx) = setup(cx);
        panel.set_open(true, cx);
        assert_eq!(panel.last(), Some(1.));
        panel.set_open(false, cx);
        assert_eq!(panel.last(), None);
    }
}
