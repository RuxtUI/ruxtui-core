use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, px, rems,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, text},
};

const RADIUS: f32 = 4.;

type OpenHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Path to the current page.
///
/// The last item is the current page, which is not a link.
///
/// ```
/// # use ruxtui::Breadcrumb;
/// Breadcrumb::new("path", "Path")
///     .items(["Projects", "Website", "Settings"])
///     .on_open(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct Breadcrumb {
    id: ElementId,
    label: SharedString,
    items: Vec<SharedString>,
    on_open: Option<OpenHandler>,
}

impl Breadcrumb {
    /// Creates an empty path. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
            on_open: None,
        }
    }

    /// Sets the pages, from the first level to the current one.
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the index of the page to open.
    pub fn on_open(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Breadcrumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let last = self.items.len().saturating_sub(1);
        let mut path = Vec::new();
        for (index, item) in self.items.into_iter().enumerate() {
            let id = (self.id.clone(), index.to_string()).into();
            let focus = focus::handle(&id, window, cx);
            let focus_visible = focus::is_visible(&focus, window);
            let colors = &cx.theme().colors;
            let (foreground, ring) = (colors.foreground, colors.ring);
            if index > 0 {
                path.push(
                    Icon::new(IconName::ChevronRight)
                        .size(rems(0.875))
                        .into_any_element(),
                );
            }
            let page = div()
                .id(index)
                .role(Role::Link)
                .aria_label(item.clone())
                .debug_selector(move || format!("ruxtui-breadcrumb-{index}"))
                .relative()
                .rounded(px(RADIUS));
            path.push(
                if index == last {
                    page.aria_selected(true).text_color(foreground)
                } else {
                    focus::track(page, &focus, cx)
                        .cursor_pointer()
                        .hover(|style| style.text_color(foreground))
                        .when(focus_visible, |this| {
                            this.child(focus::ring(ring.opacity(0.5), px(RADIUS)))
                        })
                        .when_some(self.on_open.clone(), |this, open| {
                            this.on_click(move |_, window, cx| open(&index, window, cx))
                        })
                }
                .child(item)
                .into_any_element(),
            );
        }

        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.label)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(rems(0.375))
            .text_token(text::BASE)
            .text_color(cx.theme().colors.muted_foreground)
            .children(path)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{click, draw, press};

    #[gpui::test]
    fn opens_every_page_but_the_current_one(cx: &mut TestAppContext) {
        let opened = Rc::new(RefCell::new(Vec::new()));
        let log = opened.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            Breadcrumb::new("path", "Path")
                .items(["Projects", "Website", "Settings"])
                .on_open(move |index, _, _| log.borrow_mut().push(*index))
        });
        click(cx, "ruxtui-breadcrumb-1");
        click(cx, "ruxtui-breadcrumb-2");
        assert_eq!(*opened.borrow(), [1]);
        cx.update(|window, cx| window.blur(cx));
        press(cx, "tab enter tab enter tab enter");
        assert_eq!(*opened.borrow(), [1, 0, 1, 0]);
    }
}
