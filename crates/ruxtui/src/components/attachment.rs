use gpui::{
    App, ClickEvent, ElementId, ImageSource, IntoElement, ObjectFit, ParentElement, RenderOnce,
    Role, SharedString, Styled, Window, div, img, prelude::*, rems,
};

use super::{Button, ButtonVariant, Icon, IconName, Shimmer, focus, spinner};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// How far an [`Attachment`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachmentState {
    /// Ready.
    #[default]
    Done,
    /// On its way.
    Loading,
    /// It failed. Say why in the description.
    Failed,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// File that goes with a message or with a form.
///
/// Say its kind and size, or what went wrong, in the description. It is as wide as its
/// content, up to its container.
///
/// ```
/// # use ruxtui::Attachment;
/// Attachment::new("report", "report.pdf")
///     .description("PDF, 2.4 MB")
///     .on_remove(|_, _window, _cx| { /* ... */ });
/// ```
#[derive(IntoElement)]
pub struct Attachment {
    id: ElementId,
    name: SharedString,
    description: Option<SharedString>,
    icon: IconName,
    image: Option<ImageSource>,
    pub(super) state: AttachmentState,
    remove_label: SharedString,
    on_open: Option<ClickHandler>,
    on_remove: Option<ClickHandler>,
}

impl Attachment {
    /// Creates an attachment that is ready. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            icon: IconName::File,
            image: None,
            state: AttachmentState::default(),
            remove_label: "Remove".into(),
            on_open: None,
            on_remove: None,
        }
    }

    /// Adds small text under the name.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    /// Shows a small picture of the file in the place of the icon.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Sets how far it is.
    pub fn state(mut self, state: AttachmentState) -> Self {
        self.state = state;
        self
    }

    /// Changes the word before the name in the button that removes, for other languages.
    pub fn remove_label(mut self, label: impl Into<SharedString>) -> Self {
        self.remove_label = label.into();
        self
    }

    /// Called when the user clicks the file, or presses Enter or Space on it.
    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Box::new(handler));
        self
    }

    /// Adds a button that removes the file.
    pub fn on_remove(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Attachment {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        let failed = self.state == AttachmentState::Failed;
        let loading = self.state == AttachmentState::Loading;
        let radius = theme.radius_xl();
        let hover = colors.muted.opacity(0.5);
        let focus_visible = self.on_open.is_some() && focus::is_visible(&focus, window);

        let media = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(2.5))
            .rounded(theme.radius)
            .overflow_hidden()
            .map(|this| {
                if failed {
                    this.bg(theme.destructive_tint())
                        .text_color(colors.destructive)
                } else {
                    this.bg(colors.muted)
                }
            })
            .map(|this| match self.image {
                _ if loading => this.child(spinner::indicator(rems(1.), colors.foreground)),
                Some(image) if !failed => this.child(
                    img(image)
                        .size_full()
                        .rounded(theme.radius)
                        .object_fit(ObjectFit::Cover),
                ),
                _ => this.child(Icon::new(if failed {
                    IconName::CircleExclamationPoint
                } else {
                    self.icon
                })),
            });
        let name = div().truncate().font_weight(weight::MEDIUM);
        let name = if loading {
            name.child(Shimmer::new("name", self.name.clone()))
        } else {
            name.child(self.name.clone())
        };
        let content = div()
            .flex_1()
            .min_w_0()
            .child(name)
            .children(self.description.clone().map(|description| {
                div()
                    .truncate()
                    .text_token(text::XS)
                    .text_color(if failed {
                        colors.destructive
                    } else {
                        colors.muted_foreground
                    })
                    .child(description)
            }));
        let file = div()
            .id("file")
            .debug_selector(|| "ruxtui-attachment-file".into())
            .aria_label(self.name.clone())
            .when_some(self.description, |this, text| this.aria_description(text))
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(space::SM)
            .p(space::SM)
            .rounded(radius)
            .child(media)
            .child(content)
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), radius))
            });
        let file = match self.on_open {
            Some(on_open) => focus::track(file, &focus, cx)
                .role(Role::Button)
                .cursor_pointer()
                .hover(|style| style.bg(hover))
                .on_click(on_open),
            None => file.role(Role::Group),
        };

        let border = if failed {
            colors.destructive.opacity(0.3)
        } else {
            colors.border
        };
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .min_w(rems(10.))
            .max_w_full()
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(colors.card)
            .text_color(colors.card_foreground)
            .text_token(text::BASE)
            .child(file)
            .children(self.on_remove.map(|on_remove| {
                let label = format!("{} {}", self.remove_label, self.name);
                div().flex_none().pr(space::SM).child(
                    Button::icon_only("remove", label, IconName::X)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .on_click(on_remove),
                )
            }))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    #[gpui::test]
    fn is_as_tall_in_every_state(cx: &mut TestAppContext) {
        for state in [
            AttachmentState::Done,
            AttachmentState::Loading,
            AttachmentState::Failed,
        ] {
            let cx = draw(cx, move || {
                Attachment::new("file", "report.pdf")
                    .description("PDF, 2.4 MB")
                    .image("missing.png")
                    .state(state)
            });
            assert_eq!(measure(cx).1, 58., "{state:?}");
        }
    }

    #[gpui::test]
    fn a_long_name_does_not_leave_the_container(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().flex().w(px(200.)).child(
                Attachment::new(
                    "file",
                    "a name that is much longer than the space for it.pdf",
                )
                .icon(IconName::Folder)
                .on_remove(|_, _, _| {}),
            )
        });
        let file = cx.debug_bounds("ruxtui-attachment-file").unwrap();
        assert!(file.right() <= px(200. - 28.));
    }

    #[gpui::test]
    fn opens_and_removes_apart(cx: &mut TestAppContext) {
        let counts = Rc::new((Cell::new(0), Cell::new(0)));
        let state = counts.clone();
        let cx = draw(cx, move || {
            let (open, remove) = (state.clone(), state.clone());
            Attachment::new("file", "report.pdf")
                .remove_label("Delete")
                .on_open(move |_, _, _| open.0.set(open.0.get() + 1))
                .on_remove(move |_, _, _| remove.1.set(remove.1.get() + 1))
        });
        click(cx, "ruxtui-attachment-file");
        press(cx, "enter");
        assert_eq!((counts.0.get(), counts.1.get()), (2, 0));
        press(cx, "tab space");
        assert_eq!((counts.0.get(), counts.1.get()), (2, 1));
    }
}
