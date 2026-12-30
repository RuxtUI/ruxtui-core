use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*,
};

use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Outlined box with a title above it, for related settings.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{GroupBox, Switch};
/// GroupBox::new("privacy", "Privacy").child(Switch::new("history", "Keep history"));
/// ```
#[derive(IntoElement)]
pub struct GroupBox {
    id: ElementId,
    title: SharedString,
    children: Vec<AnyElement>,
}

impl GroupBox {
    /// Creates an empty box. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for GroupBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GroupBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .text_token(text::BASE)
            .child(div().font_weight(weight::MEDIUM).child(self.title))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .p(space::LG)
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.colors.border)
                    .children(self.children),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn separates_its_children(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            GroupBox::new("privacy", "Privacy").children([div().size(px(20.)), div().size(px(20.))])
        });
        assert_eq!(measure(cx).1, 20. + 8. + (2. + 32.) + 20. + 12. + 20.);
    }
}
