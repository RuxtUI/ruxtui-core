use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*, transparent_black,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

type ChangeHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;

/// Section that opens and closes under its title.
///
/// It is controlled: the caller keeps the value, passes it to [`open`](Self::open)
/// and updates it in [`on_change`](Self::on_change). Children show only while it is
/// open. Several in a column make an [`Accordion`](super::Accordion).
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::Collapsible;
/// Collapsible::new("advanced", "Advanced options")
///     .open(true)
///     .on_change(|open, _window, _cx| println!("{open}"))
///     .child("Hidden until the user asks for it.");
/// ```
#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    title: SharedString,
    open: bool,
    on_change: Option<ChangeHandler>,
    children: Vec<AnyElement>,
}

impl Collapsible {
    /// Creates a closed section. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            open: false,
            on_change: None,
            children: Vec::new(),
        }
    }

    /// Sets whether the content shows.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with the new value when the user opens or closes it.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = focus::is_visible(&focus, window);
        let theme = cx.theme();
        let colors = &theme.colors;
        let next = !self.open;
        let icon = if self.open {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };

        let trigger = div()
            .id("trigger")
            .role(Role::Button)
            .aria_label(self.title.clone())
            .aria_expanded(self.open)
            .debug_selector(|| "ruxtui-collapsible-trigger".into())
            .map(|this| focus::track(this, &focus, cx))
            .flex()
            .items_center()
            .justify_between()
            .gap(space::SM)
            .py(ControlSize::PADDING)
            .rounded(theme.radius)
            .border_1()
            .border_color(if focus_visible {
                colors.ring
            } else {
                transparent_black()
            })
            .font_weight(weight::MEDIUM)
            .cursor_pointer()
            .hover(|style| style.underline())
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), theme.radius))
            })
            .when_some(self.on_change, |this, handler| {
                this.on_click(move |_, window, cx| handler(&next, window, cx))
            })
            .child(div().flex_1().min_w_0().child(self.title))
            .child(Icon::new(icon).color(colors.muted_foreground));

        div()
            .id(self.id)
            .w_full()
            .text_token(text::BASE)
            .child(trigger)
            .when(self.open, |this| {
                this.child(div().pb(ControlSize::PADDING).children(self.children))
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
    fn opens_and_closes_by_mouse_and_keyboard(cx: &mut TestAppContext) {
        let open = Rc::new(Cell::new(false));
        let state = open.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            Collapsible::new("advanced", "Advanced")
                .open(state.get())
                .on_change(move |open, window, _| {
                    state.set(*open);
                    window.refresh();
                })
                .child(div().h(px(50.)))
        });
        let closed = 20. + 20. + 2.;
        assert_eq!(measure(cx).1, closed);
        click(cx, "ruxtui-collapsible-trigger");
        assert!(open.get());
        assert_eq!(measure(cx).1, closed + 50. + 10.);
        press(cx, "enter");
        assert!(!open.get());
    }
}
