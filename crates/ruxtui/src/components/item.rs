use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, Window, div, prelude::*, rems, transparent_black,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Appearance of an [`Item`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemVariant {
    /// No outline and no background.
    #[default]
    Default,
    /// With an outline.
    Outline,
    /// With a subtle background.
    Muted,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Row with a title, a description and actions, for lists and settings.
///
/// Children go at the end of the row, for example a [`Button`](super::Button) or a
/// [`Switch`](super::Switch).
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, IconName, Item, ItemVariant};
/// Item::new("backup", "Backup")
///     .description("Last one yesterday")
///     .icon(IconName::Cloud)
///     .variant(ItemVariant::Outline)
///     .child(Button::new("run", "Run now"));
/// ```
#[derive(IntoElement)]
pub struct Item {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    media: Option<AnyElement>,
    variant: ItemVariant,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl Item {
    /// Creates an item. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            media: None,
            variant: ItemVariant::default(),
            on_click: None,
            children: Vec::new(),
        }
    }

    /// Adds text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows an icon before the text.
    pub fn icon(self, icon: IconName) -> Self {
        self.media(Icon::new(icon))
    }

    /// Shows any element before the text, for example an [`Avatar`](super::Avatar).
    /// It replaces the icon.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: ItemVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Makes the whole row a button. Do not add other controls to it.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl ParentElement for Item {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Item {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = self.on_click.is_some() && focus::is_visible(&focus, window);
        let theme = cx.theme();
        let colors = &theme.colors;
        let muted = colors.muted;
        let border = match self.variant {
            _ if focus_visible => colors.ring,
            ItemVariant::Outline => colors.border,
            ItemVariant::Default | ItemVariant::Muted => transparent_black(),
        };
        let role = if self.on_click.is_some() {
            Role::Button
        } else {
            Role::Group
        };

        div()
            .id(self.id)
            .role(role)
            .aria_label(self.title.clone())
            .when_some(self.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .flex()
            .items_center()
            .gap(ControlSize::PADDING)
            .w_full()
            .px(space::MD)
            .py(ControlSize::PADDING)
            .rounded(theme.radius)
            .border_1()
            .border_color(border)
            .when(self.variant == ItemVariant::Muted, |this| {
                this.bg(muted.opacity(0.5))
            })
            .text_token(text::BASE)
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), theme.radius))
            })
            .when_some(self.on_click, |this, handler| {
                focus::track(this, &focus, cx)
                    .cursor_pointer()
                    .hover(move |style| style.bg(muted))
                    .on_click(handler)
            })
            .children(self.media.map(|media| div().flex_none().child(media)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(rems(0.125))
                    .child(div().font_weight(weight::MEDIUM).child(self.title))
                    .children(
                        self.description
                            .map(|text| div().text_color(colors.muted_foreground).child(text)),
                    ),
            )
            .when(!self.children.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(space::SM)
                        .children(self.children),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    #[gpui::test]
    fn grows_with_its_content(cx: &mut TestAppContext) {
        let height = |cx: &mut TestAppContext, build: fn() -> Item| {
            measure(draw(cx, move || div().w(px(400.)).child(build()))).1
        };
        let padding_and_border = 22.;
        assert_eq!(
            height(cx, || Item::new("item", "Backup").icon(IconName::Cloud)),
            20. + padding_and_border
        );
        assert_eq!(
            height(cx, || Item::new("item", "Backup")
                .description("Yesterday")
                .variant(ItemVariant::Outline)),
            42. + padding_and_border
        );
        assert_eq!(
            height(cx, || Item::new("item", "Backup")
                .variant(ItemVariant::Muted)
                .child(div().size(px(60.)))),
            60. + padding_and_border
        );
    }

    #[gpui::test]
    fn the_whole_row_can_be_a_button(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let count = clicks.clone();
        let cx = draw(cx, move || {
            let count = count.clone();
            Item::new("item", "Backup").on_click(move |_, _, _| count.set(count.get() + 1))
        });
        click(cx, "subject");
        press(cx, "enter");
        assert_eq!(clicks.get(), 2);
    }
}
