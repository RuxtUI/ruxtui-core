use gpui::{
    App, Div, ElementId, FocusHandle, Global, Hsla, KeyDownEvent, ParentElement, Pixels, Stateful,
    Styled, WeakFocusHandle, Window, canvas, div, prelude::*, px,
};

use super::presence;

const RING_WIDTH: f32 = 3.;
const CONTROL_BORDER: f32 = 1.;

/// Focus handle that outlives the frame, keyed by the control's id.
pub(crate) fn handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.clone(), cx, |_, cx| {
            cx.focus_handle().tab_index(0).tab_stop(true)
        })
        .read(cx)
        .clone()
}

/// Control that the keyboard has just reached and that no frame has shown yet.
struct Reached(WeakFocusHandle);

impl Global for Reached {}

/// Asks the scroll areas around the focused control to show it. Call it after moving
/// focus with the keyboard. It only works for controls that use [`track`].
pub(crate) fn reveal(window: &mut Window, cx: &mut App) {
    if let Some(focused) = window.focused(cx) {
        cx.set_global(Reached(focused.downgrade()));
        // Focus may not have moved, when there is a single control.
        window.refresh();
    }
}

/// Gives focus to a control, like `track_focus`, and lets [`reveal`] find it.
pub(crate) fn track(control: Stateful<Div>, handle: &FocusHandle, cx: &App) -> Stateful<Div> {
    let reached = cx
        .try_global::<Reached>()
        .is_some_and(|reached| reached.0 == *handle);
    control.track_focus(handle).when(reached, |this| {
        this.child(
            canvas(
                |bounds, window, cx| {
                    if cx.has_global::<Reached>() {
                        cx.remove_global::<Reached>();
                    }
                    window.request_autoscroll(bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            // The ring has to be visible too.
            .inset(px(-RING_WIDTH - CONTROL_BORDER)),
        )
    })
}

pub(crate) fn is_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// Whether something inside `handle` has visible focus.
pub(crate) fn is_visible_within(handle: &FocusHandle, window: &Window, cx: &App) -> bool {
    handle.contains_focused(window, cx) && window.last_input_was_keyboard()
}

struct Follow {
    content: FocusHandle,
    open: bool,
    restore: Option<FocusHandle>,
}

/// Handle for content that opens on demand. Focus moves to its first control when it
/// opens. On close it goes back to where it was, unless the user has already moved it
/// somewhere else.
pub(crate) fn follow_open(
    id: &ElementId,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    let state = window.use_keyed_state((id.clone(), "content"), cx, |_, cx| Follow {
        content: cx.focus_handle(),
        open: false,
        restore: None,
    });
    let focused = window.focused(cx);
    let content = state.read(cx).content.clone();
    let focus_inside = focused.is_none() || content.contains_focused(window, cx);
    state.update(cx, |state, cx| {
        if open == state.open {
            return;
        }
        state.open = open;
        if open {
            state.restore = focused;
            let content = state.content.clone();
            // The content can only take focus once it is in the tree.
            window.defer(cx, move |window, cx| {
                window.focus(&content, cx);
                step_within(&content, Window::focus_next, window, cx);
            });
        } else if let Some(restore) = state.restore.take()
            && focus_inside
        {
            window.defer(cx, move |window, cx| window.focus(&restore, cx));
        }
    });
    content
}

/// Moves focus with `step`, skipping every control outside `container`.
pub(crate) fn step_within(
    container: &FocusHandle,
    step: fn(&mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) {
    let mut first_outside = None;
    loop {
        presence::step_focus(step, window, cx);
        if container.contains_focused(window, cx) {
            reveal(window, cx);
            return;
        }
        let outside = window.focused(cx);
        if outside.is_none() || outside == first_outside {
            // Went all the way around: the container has no controls.
            window.focus(container, cx);
            return;
        }
        first_outside = first_outside.or(outside);
    }
}

/// Focus handles of a group that is a single stop for Tab: the arrows move inside it.
/// The stop is the focused item, or `preferred` while the focus is elsewhere.
pub(crate) fn roving(
    ids: impl IntoIterator<Item = ElementId>,
    preferred: usize,
    window: &mut Window,
    cx: &mut App,
) -> Vec<FocusHandle> {
    let handles: Vec<_> = ids.into_iter().map(|id| handle(&id, window, cx)).collect();
    let stop = handles
        .iter()
        .position(|handle| handle.is_focused(window))
        .unwrap_or(preferred);
    handles
        .into_iter()
        .enumerate()
        .map(|(index, handle)| handle.tab_stop(index == stop))
        .collect()
}

/// Moves focus inside a [`roving`] group with the arrows, Home and End. Returns the
/// item that got it, or `None` if the key is not for the group.
pub(crate) fn rove(
    handles: &[FocusHandle],
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) -> Option<usize> {
    let keystroke = &event.keystroke;
    if keystroke.modifiers.modified() {
        return None;
    }
    let current = handles
        .iter()
        .position(|handle| handle.is_focused(window))?;
    let count = handles.len();
    let next = match keystroke.key.as_str() {
        "up" | "left" => (current + count - 1) % count,
        "down" | "right" => (current + 1) % count,
        "home" => 0,
        "end" => count - 1,
        _ => return None,
    };
    window.focus(&handles[next], cx);
    reveal(window, cx);
    cx.stop_propagation();
    Some(next)
}

/// Thinner ring inside a control whose neighbors would cover [`ring`].
pub(crate) fn inner_ring(color: Hsla) -> Div {
    div()
        .absolute()
        .inset(px(-CONTROL_BORDER))
        .border_2()
        .border_color(color)
}

/// Ring around a control with a 1px border. Drawn as a border instead of a shadow
/// because GPUI also paints shadows behind translucent fills.
pub(crate) fn ring(color: Hsla, control_radius: Pixels) -> Div {
    div()
        .absolute()
        .inset(px(-RING_WIDTH - CONTROL_BORDER))
        .rounded(control_radius + px(RING_WIDTH))
        .border(px(RING_WIDTH))
        .border_color(color)
}
