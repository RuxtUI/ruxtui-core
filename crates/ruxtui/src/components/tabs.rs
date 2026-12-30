use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Div, ElementId, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, SharedString, Stateful, Styled, Window, black, div, point, prelude::*, px,
    transparent_black,
};

use super::focus;
use crate::{
    ActiveTheme, Theme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Space between a list of tabs and its tabs.
pub(super) const LIST_PADDING: f32 = 3.;

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Names of panels that share the same place, with the open panel under them.
///
/// It is controlled: the caller keeps the index of the selected tab, updates it in
/// [`on_change`](Self::on_change) and adds only the open panel as a child.
///
/// Tab stops once in the list. The arrows, Home and End move through the tabs and
/// open them.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::Tabs;
/// # let selected = 0;
/// Tabs::new("settings", "Settings")
///     .tabs(["Account", "Password"])
///     .selected(selected)
///     .on_change(|index, _window, _cx| println!("{index}"))
///     .child(if selected == 0 { "Your name" } else { "Your password" });
/// ```
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    label: SharedString,
    tabs: Vec<SharedString>,
    selected: usize,
    on_change: Option<ChangeHandler>,
    children: Vec<AnyElement>,
}

impl Tabs {
    /// Creates an empty list of tabs. Screen readers announce `label`. The `id` must
    /// be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tabs: Vec::new(),
            selected: 0,
            on_change: None,
            children: Vec::new(),
        }
    }

    /// Sets the names, from left to right.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tabs = tabs.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the index of the open tab.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Called with the index of the tab the user opened.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Tabs {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

pub(super) fn tab_radius(theme: &Theme) -> Pixels {
    theme.radius - px(2.)
}

/// Look of a tab on the muted fill of its list: the open one is raised.
pub(super) fn surface(
    tab: Stateful<Div>,
    is_open: bool,
    focus_visible: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let colors = &theme.colors;
    let foreground = colors.foreground;
    let border = match (focus_visible, is_open && theme.is_dark()) {
        (true, _) => colors.ring,
        (_, true) => colors.input,
        _ => transparent_black(),
    };
    tab.rounded(tab_radius(theme))
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .text_color(foreground.opacity(0.7))
        .hover(|style| style.text_color(foreground))
        .when(is_open, |this| {
            this.text_color(foreground).map(|this| {
                if theme.is_dark() {
                    return this.bg(theme.control_fill());
                }
                this.bg(colors.background).shadow(vec![BoxShadow {
                    color: black().opacity(0.1),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(3.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            })
        })
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.tabs.len();
        let selected = self.selected.min(count.saturating_sub(1));
        let handles = focus::roving(
            (0..count).map(|index| (self.id.clone(), index.to_string()).into()),
            selected,
            window,
            cx,
        );
        let on_change = self.on_change;
        let open: ChangeHandler = Rc::new(move |index, window, cx| {
            if let Some(on_change) = &on_change
                && *index != selected
            {
                on_change(index, window, cx);
            }
        });
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = tab_radius(theme);
        let open_name = self.tabs.get(selected).cloned();

        let tabs: Vec<_> = self
            .tabs
            .into_iter()
            .zip(&handles)
            .enumerate()
            .map(|(index, (name, handle))| {
                let is_open = index == selected;
                let focus_visible = focus::is_visible(handle, window);
                let open = open.clone();
                div()
                    .id(index)
                    .role(Role::Tab)
                    .aria_label(name.clone())
                    .aria_selected(is_open)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .debug_selector(move || format!("ruxtui-tab-{index}"))
                    .map(|this| focus::track(this, handle, cx))
                    .flex()
                    .items_center()
                    .h_full()
                    .px(space::SM)
                    .map(|this| surface(this, is_open, focus_visible, theme))
                    .when(focus_visible, |this| {
                        this.child(focus::ring(colors.ring.opacity(0.5), radius))
                    })
                    .on_click(move |_, window, cx| open(&index, window, cx))
                    .child(name)
            })
            .collect();

        let list = div()
            .id("list")
            .role(Role::TabList)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .self_start()
            .h(ControlSize::Md.height())
            .p(px(LIST_PADDING))
            .rounded(theme.radius)
            .bg(colors.muted)
            .font_weight(weight::MEDIUM)
            .on_key_down(move |event, window, cx| {
                if let Some(index) = focus::rove(&handles, event, window, cx) {
                    open(&index, window, cx);
                }
            })
            .children(tabs);

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .text_token(text::BASE)
            .child(list)
            .when(!self.children.is_empty(), |this| {
                this.child(
                    div()
                        .id("panel")
                        .role(Role::TabPanel)
                        .when_some(open_name, |this, name| this.aria_label(name))
                        .children(self.children),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    fn open(cx: &mut TestAppContext) -> (Rc<RefCell<Vec<usize>>>, &mut VisualTestContext) {
        let opened = Rc::new(RefCell::new(vec![0]));
        let log = opened.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let selected = *log.borrow().last().unwrap();
            Tabs::new("settings", "Settings")
                .tabs(["Account", "Password", "Team"])
                .selected(selected)
                .on_change(move |index, window, _| {
                    log.borrow_mut().push(*index);
                    window.refresh();
                })
                .child(div().h(px(10. * (selected + 1) as f32)))
        });
        (opened, cx)
    }

    #[gpui::test]
    fn a_click_opens_a_tab_once(cx: &mut TestAppContext) {
        let (opened, cx) = open(cx);
        assert_eq!(measure(cx).1, 32. + 8. + 10.);
        click(cx, "ruxtui-tab-2");
        click(cx, "ruxtui-tab-2");
        assert_eq!(*opened.borrow(), [0, 2]);
        assert_eq!(measure(cx).1, 32. + 8. + 30.);
    }

    #[gpui::test]
    fn arrows_open_and_wrap_around(cx: &mut TestAppContext) {
        let (opened, cx) = open(cx);
        press(cx, "tab right end right left");
        assert_eq!(*opened.borrow(), [0, 1, 2, 0, 2]);
    }

    #[gpui::test]
    fn an_index_after_the_last_opens_the_last(cx: &mut TestAppContext) {
        let cx = draw(cx, || Tabs::new("tabs", "Tabs").tabs(["One"]).selected(9));
        assert_eq!(measure(cx).1, 32.);
    }
}
