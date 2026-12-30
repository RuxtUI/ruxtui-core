use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, px,
};

use super::focus;
use crate::ActiveTheme;

const RADIUS: f32 = 4.;

type ClickHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Text that opens an address or a screen.
///
/// For an action, use [`Button`](super::Button).
///
/// ```
/// # use ruxtui::Link;
/// Link::new("docs", "Documentation").href("https://gpui.rs");
/// ```
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    label: SharedString,
    on_click: Option<ClickHandler>,
}

impl Link {
    /// Creates a link. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on_click: None,
        }
    }

    /// Opens this address in the browser.
    pub fn href(self, url: impl Into<SharedString>) -> Self {
        let url = url.into();
        self.on_click(move |_, cx| cx.open_url(&url))
    }

    /// Called on click, or on Enter while focused. Use it to open a screen of the
    /// application. It replaces [`href`](Self::href).
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = focus::is_visible(&focus, window);
        let ring = cx.theme().colors.ring;
        div()
            .id(self.id)
            .role(Role::Link)
            .aria_label(self.label.clone())
            .map(|this| focus::track(this, &focus, cx))
            .relative()
            .rounded(px(RADIUS))
            .cursor_pointer()
            .underline()
            .hover(|style| style.opacity(0.8))
            .when(focus_visible, |this| {
                this.child(focus::ring(ring.opacity(0.5), px(RADIUS)))
            })
            .when_some(self.on_click, |this, handler| {
                this.on_click(move |_, window, cx| handler(window, cx))
            })
            .child(self.label)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{click, draw, press};

    #[gpui::test]
    fn opens_the_address_by_mouse_and_keyboard(cx: &mut TestAppContext) {
        let cx = draw(cx, || Link::new("docs", "Docs").href("https://gpui.rs"));
        assert_eq!(cx.opened_url(), None);
        click(cx, "subject");
        assert_eq!(cx.opened_url().as_deref(), Some("https://gpui.rs"));

        let cx = draw(cx, || Link::new("docs", "Docs").href("https://zed.dev"));
        press(cx, "tab enter");
        assert_eq!(cx.opened_url().as_deref(), Some("https://zed.dev"));
    }
}
