use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Empty, FocusHandle, IntoElement, MouseButton, ParentElement,
    Pixels, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window, anchored, black,
    deferred, div, point, prelude::*, px, relative, rems,
};

use super::{Button, ButtonVariant, IconName, focus, overlay, presence};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

const WIDTH: f32 = 384.;
const WINDOW_MARGIN: f32 = 16.;
/// Stronger than the 10% of shadcn, which also blurs the page. GPUI cannot blur.
const BACKDROP: f32 = 0.4;
/// Takes the place of the 95% zoom of shadcn. GPUI cannot scale an element.
const RISE: f32 = 8.;

type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

struct State {
    focus: FocusHandle,
    open: bool,
    restore: Option<FocusHandle>,
}

/// Window over the content that asks for attention or input.
///
/// It is controlled: render it always, set [`open`](Self::open), and close it in
/// [`on_close`](Self::on_close), which runs on Escape, on the close button and on a
/// click outside. While open, Tab stays inside. Closing gives focus back to the
/// control that had it.
///
/// It fades out when it closes, so keep passing the same content.
///
/// [`Styled`] methods adjust the panel, for example `.max_w(px(560.))`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, Dialog};
/// Dialog::new("rename", "Rename project")
///     .description("Links to the old name stop working.")
///     .open(true)
///     .on_close(|_window, _cx| { /* ... */ })
///     .child("Content")
///     .action(Button::new("save", "Save"));
/// ```
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    open: bool,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    on_close: Option<CloseHandler>,
    style: StyleRefinement,
    question: bool,
}

impl Dialog {
    /// Creates a closed dialog. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            open: false,
            children: Vec::new(),
            actions: Vec::new(),
            on_close: None,
            style: StyleRefinement::default(),
            question: false,
        }
    }

    /// Supporting text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Adds a control to the footer. Call it once for each, the main action last.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Called when the user asks to close the dialog.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Turns it into the panel of an [`AlertDialog`](super::AlertDialog): only an
    /// action or Escape closes it.
    pub(super) fn question(mut self) -> Self {
        self.question = true;
        self
    }

    /// Moves focus in when the dialog opens and back when it closes.
    fn follow_focus(&self, window: &mut Window, cx: &mut App) -> FocusHandle {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| State {
            focus: cx.focus_handle(),
            open: false,
            restore: None,
        });
        let focused = window.focused(cx);
        let open = self.open;
        state.update(cx, |state, cx| {
            let panel = state.focus.clone();
            if open == state.open {
                return panel;
            }
            state.open = open;
            if open {
                state.restore = focused;
                let panel = panel.clone();
                // The panel can only take focus once it is in the tree.
                window.defer(cx, move |window, cx| {
                    window.focus(&panel, cx);
                    focus::step_within(&panel, Window::focus_next, window, cx);
                });
            } else {
                let restore = state.restore.take();
                let panel = panel.clone();
                window.defer(cx, move |window, cx| match restore {
                    Some(restore) => window.focus(&restore, cx),
                    None if panel.contains_focused(window, cx) => window.blur(cx),
                    None => {}
                });
            }
            panel
        })
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Dialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self.follow_focus(window, cx);
        let Some(presence) = presence::follow(&self.id, &focus, self.open, window, cx) else {
            return Empty.into_any_element();
        };

        let viewport = window.viewport_size();
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius_xl();
        let on_close = self.on_close.unwrap_or_else(|| Rc::new(|_, _| {}));

        let header = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(if self.question {
                rems(0.375)
            } else {
                space::SM
            })
            .child(
                div()
                    .text_token(text::LG)
                    .when(!self.question, |this| {
                        this.pr(space::XL).line_height(relative(1.))
                    })
                    .font_weight(weight::MEDIUM)
                    .child(self.title.clone()),
            )
            .children(
                self.description
                    .clone()
                    .map(|text| div().text_color(colors.muted_foreground).child(text)),
            );

        let body = (!self.children.is_empty()).then(|| {
            // The padding keeps focus rings from being clipped by the scroll area.
            div()
                .id("body")
                .flex()
                .flex_col()
                .gap(space::LG)
                .min_h_0()
                .mx(rems(-space::LG.0))
                .px(space::LG)
                .my(px(-4.))
                .py(px(4.))
                .overflow_y_scroll()
                .children(self.children)
        });

        let footer = (!self.actions.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .justify_end()
                .gap(space::SM)
                .mx(rems(-space::LG.0))
                .mb(rems(-space::LG.0))
                .p(space::LG)
                .rounded_b(radius - px(1.))
                .border_t_1()
                .border_color(colors.border)
                .bg(colors.muted.opacity(0.5))
                .children(self.actions)
        });

        let close = (!self.question).then(|| {
            let on_close = on_close.clone();
            div()
                .absolute()
                .top(space::SM)
                .right(space::SM)
                .debug_selector(|| "ruxtui-dialog-close".into())
                .child(
                    Button::icon_only("close", "Close", IconName::X)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .on_click(move |_, window, cx| on_close(window, cx)),
                )
        });

        let trap = |step: fn(&mut Window, &mut App)| {
            let panel = focus.clone();
            move |window: &mut Window, cx: &mut App| focus::step_within(&panel, step, window, cx)
        };
        let (next, previous) = (trap(Window::focus_next), trap(Window::focus_prev));
        let escape = on_close.clone();
        let mut panel = div()
            .id(self.id)
            .role(if self.question {
                Role::AlertDialog
            } else {
                Role::Dialog
            })
            .aria_label(self.title)
            .when_some(self.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .debug_selector(|| "ruxtui-dialog".into())
            .track_focus(&focus)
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
            .top(px(RISE * (1. - presence.shown)))
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .max_w(px(WIDTH))
            .max_h(viewport.height - px(WINDOW_MARGIN * 2.))
            .p(space::LG)
            .rounded(radius)
            .border_1()
            .border_color(colors.foreground.opacity(0.1))
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .text_token(text::BASE);
        panel.style().refine(&self.style);

        let overlay = div()
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                if !self.question {
                    on_close(window, cx);
                }
            })
            .flex()
            .items_center()
            .justify_center()
            .w(viewport.width)
            .h(viewport.height)
            .p(px(WINDOW_MARGIN))
            .bg(black().opacity(BACKDROP))
            .child(
                panel
                    .child(header)
                    .children(body)
                    .children(footer)
                    .children(close),
            )
            .opacity(presence.shown);

        let origin = point(Pixels::ZERO, Pixels::ZERO);
        deferred(anchored().position(origin).child(presence.wrap(overlay)))
            .with_priority(overlay::DIALOG_LAYER)
            .into_any_element()
    }
}
