use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, relative,
};

use super::selection;
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

const NAME_WIDTH: f32 = 1. / 3.;

/// Names and values, such as the details of an order.
///
/// ```
/// # use ruxtui::DescriptionList;
/// DescriptionList::new("order", "Order")
///     .items([("Number", "1042"), ("Status", "Paid")]);
/// ```
#[derive(IntoElement)]
pub struct DescriptionList {
    id: ElementId,
    label: SharedString,
    items: Vec<(SharedString, SharedString)>,
}

impl DescriptionList {
    /// Creates an empty list. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
        }
    }

    /// Sets the pairs of name and value.
    pub fn items<Name, Value>(mut self, items: impl IntoIterator<Item = (Name, Value)>) -> Self
    where
        Name: Into<SharedString>,
        Value: Into<SharedString>,
    {
        self.items = items
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        self
    }
}

impl RenderOnce for DescriptionList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        div()
            .id(self.id)
            .role(Role::DescriptionList)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .text_token(text::BASE)
            .children(
                self.items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, value))| {
                        div()
                            .id(index)
                            .flex()
                            .gap(space::LG)
                            .py(space::SM)
                            .when(index > 0, |this| {
                                this.border_t_1().border_color(colors.border)
                            })
                            .child(
                                div()
                                    .id("name")
                                    .role(Role::Term)
                                    .aria_label(name.clone())
                                    .flex_none()
                                    .w(relative(NAME_WIDTH))
                                    .text_color(colors.muted_foreground)
                                    .child(selection::text(name)),
                            )
                            .child(
                                div()
                                    .id("value")
                                    .role(Role::Definition)
                                    .aria_label(value.clone())
                                    .flex_1()
                                    .min_w_0()
                                    .child(selection::text(value)),
                            )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn has_a_line_between_the_rows(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(300.)).child(
                DescriptionList::new("order", "Order")
                    .items([("Number", "1042"), ("Status", "Paid")]),
            )
        });
        assert_eq!(measure(cx), (300., 2. * 36. + 1.));
    }
}
