use gpui::{
    AnyElement, App, ElementId, Empty, IntoElement, ParentElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px, relative, rems,
};

use super::{
    modal::{self, Modal},
    window_frame,
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

const WIDTH: f32 = 384.;
const WINDOW_MARGIN: f32 = 16.;
/// Takes the place of the 95% zoom of shadcn. GPUI cannot scale an element.
pub(super) const RISE: f32 = 8.;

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
    modal: Modal,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Dialog {
    /// Creates a closed dialog. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            modal: Modal::new(id.into(), title.into()),
            children: Vec::new(),
            actions: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Supporting text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.modal.description = Some(description.into());
        self
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.modal.open = open;
        self
    }

    /// Adds a control to the footer. Call it once for each, the main action last.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Called when the user asks to close the dialog.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.modal.on_close(handler);
        self
    }

    /// Turns it into the panel of an [`AlertDialog`](super::AlertDialog): only an
    /// action or Escape closes it.
    pub(super) fn question(mut self) -> Self {
        self.modal.question = true;
        self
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
        let question = self.modal.question;
        let title = self.modal.title.clone();
        let description = self.modal.description.clone();
        let Some(shown) = self.modal.follow(window, cx) else {
            return Empty.into_any_element();
        };

        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius_xl();

        let header = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(if question { rems(0.375) } else { space::SM })
            .child(
                div()
                    .text_token(text::LG)
                    .when(!question, |this| {
                        this.pr(space::XL).line_height(relative(1.))
                    })
                    .font_weight(weight::MEDIUM)
                    .child(title),
            )
            .children(
                description.map(|text| div().text_color(colors.muted_foreground).child(text)),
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

        let close = (!question).then(|| shown.close_button("ruxtui-dialog-close", space::SM));

        let mut panel = shown
            .panel("ruxtui-dialog", cx)
            .top(px(RISE * (1. - shown.progress())))
            .gap(space::LG)
            .w_full()
            .max_w(px(WIDTH))
            .max_h(window_frame::content_bounds(window).size.height - px(WINDOW_MARGIN * 2.))
            .p(space::LG)
            .rounded(radius)
            .border_1()
            .border_color(colors.foreground.opacity(0.1));
        panel.style().refine(&self.style);

        let backdrop = modal::backdrop(window, cx)
            .items_center()
            .justify_center()
            .p(px(WINDOW_MARGIN))
            .child(
                panel
                    .child(header)
                    .children(body)
                    .children(footer)
                    .children(close),
            );
        shown.layer(backdrop, window)
    }
}
