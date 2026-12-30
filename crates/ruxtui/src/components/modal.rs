//! Base of the panels that cover the page until they close.
//!
//! [`Modal::follow`] moves the focus and tells whether the panel is on screen. Then
//! [`Shown::panel`] is the panel, with the keyboard trap and Escape, and
//! [`Shown::layer`] puts the [`backdrop`] with the panel over the page.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, MouseButton, Rems, Role, SharedString,
    Stateful, Window, anchored, black, deferred, div, prelude::*,
};

use super::{
    Button, ButtonVariant, IconName, focus, overlay,
    presence::{self, Presence},
    window_frame,
};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{ControlSize, TextToken as _, text},
};

/// Stronger than the 10% of shadcn, which also blurs the page. GPUI cannot blur.
const BACKDROP: f32 = 0.4;

pub(super) type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

struct State {
    focus: FocusHandle,
    open: bool,
    restore: Option<FocusHandle>,
}

pub(super) struct Modal {
    pub id: ElementId,
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub open: bool,
    /// Whether it needs an answer: a click outside does not close it.
    pub question: bool,
    /// How long it takes to enter or leave.
    pub duration: Duration,
    on_close: CloseHandler,
}

impl Modal {
    pub fn new(id: ElementId, title: SharedString) -> Self {
        Self {
            id,
            title,
            description: None,
            open: false,
            question: false,
            duration: presence::DURATION,
            on_close: Rc::new(|_, _| {}),
        }
    }

    pub fn on_close(&mut self, handler: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_close = Rc::new(handler);
    }

    /// Returns `None` while there is nothing to draw. Call it on every render.
    pub fn follow(self, window: &mut Window, cx: &mut App) -> Option<Shown> {
        let state = self.follow_focus(window, cx);
        let focus = state.read(cx).focus.clone();
        let presence = presence::follow(self.duration, &self.id, &focus, self.open, window, cx)?;
        Some(Shown {
            modal: self,
            state,
            focus,
            presence,
        })
    }

    /// Moves focus in when the panel opens and back when it closes.
    fn follow_focus(&self, window: &mut Window, cx: &mut App) -> Entity<State> {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| State {
            focus: cx.focus_handle(),
            open: false,
            restore: None,
        });
        let focused = window.focused(cx);
        let open = self.open;
        state.update(cx, |state, cx| {
            if open == state.open {
                return;
            }
            let panel = state.focus.clone();
            state.open = open;
            if open {
                state.restore = focused;
                // The panel can only take focus once it is in the tree.
                window.defer(cx, move |window, cx| {
                    window.focus(&panel, cx);
                    focus::step_within(&panel, Window::focus_next, window, cx);
                });
            } else {
                let restore = state.restore.take();
                window.defer(cx, move |window, cx| match restore {
                    Some(restore) => window.focus(&restore, cx),
                    None if panel.contains_focused(window, cx) => window.blur(cx),
                    None => {}
                });
            }
        });
        state
    }
}

/// A [`Modal`] that is on screen, even if on its way out.
pub(super) struct Shown {
    modal: Modal,
    state: Entity<State>,
    focus: FocusHandle,
    presence: Presence,
}

impl Shown {
    /// How far in it is: 0 is gone and 1 is fully there.
    pub fn progress(&self) -> f32 {
        self.presence.shown
    }

    /// Closes the panel to do something else. The focus goes back at once, and not in the
    /// next frame, so that another panel opened now gives it back to the same place.
    pub fn leave(&self) -> impl Fn(&mut Window, &mut App) + 'static {
        let (state, on_close) = (self.state.clone(), self.modal.on_close.clone());
        move |window, cx| {
            on_close(window, cx);
            match state.update(cx, |state, _| state.restore.take()) {
                Some(restore) => window.focus(&restore, cx),
                None => window.blur(cx),
            }
        }
    }

    /// What closes the panel.
    pub fn on_close(&self) -> CloseHandler {
        self.modal.on_close.clone()
    }

    /// Panel without size, padding or edges.
    pub fn panel(&self, selector: &'static str, cx: &App) -> Stateful<Div> {
        let colors = &cx.theme().colors;
        let trap = |step: fn(&mut Window, &mut App)| {
            let panel = self.focus.clone();
            move |window: &mut Window, cx: &mut App| focus::step_within(&panel, step, window, cx)
        };
        let (next, previous) = (trap(Window::focus_next), trap(Window::focus_prev));
        let escape = self.modal.on_close.clone();
        div()
            .id(self.modal.id.clone())
            .role(if self.modal.question {
                Role::AlertDialog
            } else {
                Role::Dialog
            })
            .aria_label(self.modal.title.clone())
            .when_some(self.modal.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .debug_selector(move || selector.into())
            .key_context(overlay::KEY_CONTEXT)
            .track_focus(&self.focus)
            .tab_group()
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    escape(window, cx);
                    cx.stop_propagation();
                }
            })
            .occlude()
            .relative()
            .flex()
            .flex_col()
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .text_token(text::BASE)
    }

    /// Close button for the top right corner of the panel. Add it last, so that focus
    /// starts on the content.
    pub fn close_button(&self, selector: &'static str, inset: Rems) -> Div {
        let on_close = self.modal.on_close.clone();
        div()
            .absolute()
            .top(inset)
            .right(inset)
            .debug_selector(move || selector.into())
            .child(
                Button::icon_only("close", "Close", IconName::X)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .on_click(move |_, window, cx| on_close(window, cx)),
            )
    }

    /// Paints the backdrop, with the panel inside, over the whole window.
    pub fn layer(self, backdrop: Div, window: &Window) -> AnyElement {
        let Modal {
            question, on_close, ..
        } = self.modal;
        let backdrop = backdrop
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                if !question {
                    on_close(window, cx);
                }
            })
            .opacity(self.presence.shown);
        let origin = window_frame::content_bounds(window).origin;
        deferred(
            anchored()
                .position(origin)
                .child(self.presence.wrap(backdrop)),
        )
        .with_priority(overlay::DIALOG_LAYER)
        .into_any_element()
    }
}

/// Covers the window. The caller places the panel in it.
pub(super) fn backdrop(window: &Window, cx: &App) -> Div {
    window_frame::cover(window, cx)
        .occlude()
        .flex()
        .bg(black().opacity(BACKDROP))
}
