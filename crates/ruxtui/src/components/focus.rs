use gpui::{App, Div, ElementId, FocusHandle, Hsla, Pixels, Styled, Window, div, px};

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

pub(crate) fn is_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// Whether something inside `handle` has visible focus.
pub(crate) fn is_visible_within(handle: &FocusHandle, window: &Window, cx: &App) -> bool {
    handle.contains_focused(window, cx) && window.last_input_was_keyboard()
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
        step(window, cx);
        if container.contains_focused(window, cx) {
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
