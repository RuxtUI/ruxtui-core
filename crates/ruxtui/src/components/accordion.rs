use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*,
};

use super::Collapsible;
use crate::ActiveTheme;

/// Column of [`Collapsible`] sections with a line between them.
///
/// Each section keeps its own value, so the caller decides whether one or many can
/// be open.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Accordion, Collapsible};
/// Accordion::new("faq", "Questions").items([
///     Collapsible::new("refund", "Can I get a refund?")
///         .open(true)
///         .child("Yes, for 30 days."),
///     Collapsible::new("cancel", "Can I cancel?"),
/// ]);
/// ```
#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    label: SharedString,
    items: Vec<Collapsible>,
}

impl Accordion {
    /// Creates an empty accordion. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
        }
    }

    /// Sets the sections. Their `id`s only need to be unique in the accordion.
    pub fn items(mut self, items: impl IntoIterator<Item = Collapsible>) -> Self {
        self.items = items.into_iter().collect();
        self
    }
}

impl RenderOnce for Accordion {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let border = cx.theme().colors.border;
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .children(self.items.into_iter().enumerate().map(|(index, item)| {
                div()
                    .when(index > 0, |this| this.border_t_1().border_color(border))
                    .child(item)
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn has_a_line_between_the_sections(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(300.)).child(
                Accordion::new("faq", "Questions")
                    .items((0..3).map(|id| Collapsible::new(id, "Question"))),
            )
        });
        assert_eq!(measure(cx), (300., 3. * 42. + 2.));
    }
}
