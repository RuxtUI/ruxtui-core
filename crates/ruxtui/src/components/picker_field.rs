use gpui::{
    AnyElement, App, CursorStyle, Div, ElementId, FocusHandle, ParentElement, Role, SharedString,
    Stateful, Styled, Window, div, prelude::*, px,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space},
};

/// Field that shows a choice and is activated to change it.
pub(super) struct PickerField<'a> {
    pub id: &'a ElementId,
    pub label: SharedString,
    pub placeholder: SharedString,
    pub value: Option<SharedString>,
    pub icon: Option<IconName>,
    pub size: ControlSize,
    /// Whether the layer it opens is showing. `None` for a field that opens none.
    pub open: Option<bool>,
    /// Shows the ring of the focus after a click too, while the field waits for input.
    pub waiting: bool,
    /// Takes the place of the text of the value and the placeholder. Screen readers
    /// still get those.
    pub content: Option<AnyElement>,
    /// While the open layer has the focus of the field, a handle for the place of the field
    /// in the Tab order.
    pub place: Option<FocusHandle>,
    pub disabled: bool,
    pub invalid: bool,
}

impl PickerField<'_> {
    /// Draws the field. The caller adds the keys and the click, unless it is disabled, and
    /// what goes after the text.
    pub fn draw(self, focus: &FocusHandle, window: &Window, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let hover = colors.input.opacity(if theme.is_dark() { 0.5 } else { 0. });
        let radius = match self.size {
            ControlSize::Sm => theme.radius_sm(),
            ControlSize::Md | ControlSize::Lg => theme.radius,
        };
        let focus_visible = !self.disabled && (self.waiting || focus::is_visible(focus, window));
        let border = if self.invalid {
            colors.destructive
        } else if focus_visible {
            colors.ring
        } else {
            colors.input
        };
        // The focus comes first: unlike a text field, there is no caret to show it.
        let ring = if focus_visible {
            Some(colors.ring.opacity(0.5))
        } else {
            let alpha = if theme.is_dark() { 0.4 } else { 0.2 };
            self.invalid.then(|| colors.destructive.opacity(alpha))
        };

        div()
            .id(self.id.clone())
            .role(Role::ComboBox)
            .aria_label(self.label)
            .when_some(self.open, |this, open| this.aria_expanded(open))
            .when_some(self.value.clone(), |this, value| this.aria_value(value))
            .aria_placeholder(self.placeholder.clone())
            .flex()
            .items_center()
            .gap(px(6.))
            .w_full()
            .h(self.size.height())
            .pl(ControlSize::PADDING)
            .pr(space::SM)
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(theme.control_fill())
            .text_color(if self.value.is_some() {
                colors.foreground
            } else {
                colors.muted_foreground
            })
            .text_token(self.size.text())
            .when_some(ring, |this, color| this.child(focus::ring(color, radius)))
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let this = match self.place {
                    Some(place) => this.child(div().absolute().track_focus(&place)),
                    None => focus::track(this, focus, cx),
                };
                this.cursor_pointer().hover(|style| style.bg(hover))
            })
            .children(
                self.icon
                    .map(|icon| Icon::new(icon).color(colors.muted_foreground)),
            )
            .child(
                div().flex_1().min_w_0().truncate().child(
                    self.content.unwrap_or_else(|| {
                        self.value.unwrap_or(self.placeholder).into_any_element()
                    }),
                ),
            )
    }
}
