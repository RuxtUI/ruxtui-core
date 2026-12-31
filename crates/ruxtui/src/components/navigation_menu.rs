use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent,
    RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px, relative, rems,
};

use super::{
    Align, Icon, IconName, Side, focus,
    overlay::{self, Placement},
};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Width of a column of links.
const COLUMN: f32 = 240.;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Place that a [`NavigationItem`] leads to, inside its panel.
pub struct NavigationLink {
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<IconName>,
    on_click: Option<ClickHandler>,
}

impl NavigationLink {
    /// Creates a link.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            on_click: None,
        }
    }

    /// Adds text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows an icon before the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Called on click, Enter and Space, after the panel closes.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// Entry of a [`NavigationMenu`]. With links it opens a panel. Without them it is a link
/// itself.
pub struct NavigationItem {
    label: SharedString,
    links: Vec<NavigationLink>,
    columns: u8,
    current: bool,
    on_click: Option<ClickHandler>,
}

impl NavigationItem {
    /// Creates an item without links.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            links: Vec::new(),
            columns: 1,
            current: false,
            on_click: None,
        }
    }

    /// Adds a link to the panel.
    pub fn link(mut self, link: NavigationLink) -> Self {
        self.links.push(link);
        self
    }

    /// Sets in how many columns the panel shows the links. By default it is 1.
    ///
    /// # Panics
    ///
    /// If `columns` is 0.
    pub fn columns(mut self, columns: u8) -> Self {
        assert!(columns > 0, "a navigation panel must have a column");
        self.columns = columns;
        self
    }

    /// Marks the place where the user is.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Called on click, Enter and Space. An item with links opens its panel instead.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// Row with the main places of an application, which open panels with links.
///
/// It keeps by itself which panel is open. For the commands of a window, use
/// [`Menubar`](super::Menubar), and for a column of places, use
/// [`Sidebar`](super::Sidebar).
///
/// Tab stops once in the row, and Left and Right move in it. Click, Enter, Space and Down
/// open a panel. While one is open, moving the pointer to another item opens that one. In
/// the panel the arrows and Tab move between the links, and Escape goes back to the row.
///
/// ```
/// # use ruxtui::{NavigationItem, NavigationLink, NavigationMenu};
/// NavigationMenu::new("places", "Main")
///     .item(NavigationItem::new("Home").current(true))
///     .item(
///         NavigationItem::new("Library")
///             .link(NavigationLink::new("Albums").description("Everything you saved."))
///             .link(NavigationLink::new("Artists")),
///     );
/// ```
#[derive(IntoElement)]
pub struct NavigationMenu {
    id: ElementId,
    label: SharedString,
    items: Vec<NavigationItem>,
}

impl NavigationMenu {
    /// Creates an empty row. Screen readers announce `label`. The `id` must be unique in
    /// the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
        }
    }

    /// Adds an item at the end.
    pub fn item(mut self, item: NavigationItem) -> Self {
        self.items.push(item);
        self
    }
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    opened: Entity<Option<usize>>,
    items: Rc<[FocusHandle]>,
}

impl Behavior {
    fn open(&self, index: usize, window: &mut Window, cx: &mut App) {
        // The panel gives the focus back to the item it belongs to.
        window.focus(&self.items[index], cx);
        self.set(Some(index), cx);
    }

    fn set(&self, index: Option<usize>, cx: &mut App) {
        self.opened.update(cx, |opened, cx| {
            *opened = index;
            cx.notify();
        });
    }

    fn is_open(&self, index: usize, cx: &App) -> bool {
        *self.opened.read(cx) == Some(index)
    }
}

fn link(
    index: usize,
    link: NavigationLink,
    columns: u8,
    handle: &FocusHandle,
    behavior: &Behavior,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let (muted, radius) = (colors.muted, theme.radius_sm());
    let close = behavior.clone();
    let on_click = link.on_click;
    let row = focus::track(div().id(index), handle, cx)
        .role(Role::Link)
        .aria_label(link.title.clone())
        .when_some(link.description.clone(), |this, text| {
            this.aria_description(text)
        })
        .debug_selector(move || format!("ruxtui-navigation-link-{index}"))
        .relative()
        .flex()
        .gap(space::SM)
        .size_full()
        .p(space::SM)
        .rounded(radius)
        .cursor_pointer()
        .hover(|style| style.bg(muted))
        .when(focus::is_visible(handle, window), |this| {
            this.bg(muted)
                .child(focus::inner_ring(colors.ring).inset_0().rounded(radius))
        })
        .on_click(move |event, window, cx| {
            close.set(None, cx);
            if let Some(on_click) = &on_click {
                on_click(event, window, cx);
            }
        })
        .children(link.icon.map(|icon| {
            div()
                .flex_none()
                .mt(rems(0.125))
                .child(Icon::new(icon).color(colors.muted_foreground))
        }))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(rems(0.125))
                .child(div().font_weight(weight::MEDIUM).child(link.title))
                .children(
                    link.description
                        .map(|text| div().text_color(colors.muted_foreground).child(text)),
                ),
        );
    div()
        .flex_none()
        .w(relative(1. / f32::from(columns)))
        .child(row)
        .into_any_element()
}

fn panel(
    label: SharedString,
    links: Vec<NavigationLink>,
    columns: u8,
    content: &FocusHandle,
    behavior: &Behavior,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let handles: Vec<_> = (0..links.len())
        .map(|index| focus::handle(&("link", index).into(), window, cx))
        .collect();
    let links: Vec<_> = links
        .into_iter()
        .zip(&handles)
        .enumerate()
        .map(|(index, (item, handle))| link(index, item, columns, handle, behavior, window, cx))
        .collect();
    let trap = |step: fn(&mut Window, &mut App)| {
        let content = content.clone();
        move |window: &mut Window, cx: &mut App| focus::step_within(&content, step, window, cx)
    };
    let (next, previous) = (trap(Window::focus_next), trap(Window::focus_prev));
    let escape = behavior.clone();
    overlay::surface(cx)
        .id("panel")
        .role(Role::Group)
        .aria_label(label)
        .debug_selector(|| "ruxtui-navigation-panel".into())
        .track_focus(content)
        .tab_group()
        .on_action(move |_: &FocusNext, window, cx| next(window, cx))
        .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                escape.set(None, cx);
                cx.stop_propagation();
            } else {
                focus::rove(&handles, event, window, cx);
            }
        })
        .w(px(COLUMN * f32::from(columns)))
        .p(space::XS)
        .child(div().flex().flex_wrap().w_full().children(links))
}

impl RenderOnce for NavigationMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.items.len();
        let ids: Vec<ElementId> = (0..count)
            .map(|index| (self.id.clone(), index.to_string()).into())
            .collect();
        let current = self.items.iter().position(|item| item.current);
        let state = window.use_keyed_state((self.id.clone(), "opened"), cx, |_, _| None);
        let opened = (*state.read(cx)).or(current).filter(|index| *index < count);
        let handles = focus::roving(ids.iter().cloned(), opened.unwrap_or(0), window, cx);
        let behavior = Behavior {
            opened: state,
            items: handles.into(),
        };

        let has_panel: Vec<_> = self
            .items
            .iter()
            .map(|item| !item.links.is_empty())
            .collect();
        let mut children: Vec<AnyElement> = Vec::new();
        for (index, (item, id)) in self.items.into_iter().zip(&ids).enumerate() {
            let handle = &behavior.items[index];
            let has_panel = has_panel[index];
            let is_open = has_panel && behavior.is_open(index, cx);
            let content = focus::follow_open(id, is_open, window, cx);

            let theme = cx.theme();
            let colors = &theme.colors;
            let (muted, radius) = (colors.muted, theme.radius);
            let (click, pointer) = (behavior.clone(), behavior.clone());
            let on_click = item.on_click;
            let button = focus::track(div().id(index), handle, cx)
                .role(if has_panel { Role::Button } else { Role::Link })
                .aria_label(if item.current {
                    format!("{}, current page", item.label).into()
                } else {
                    item.label.clone()
                })
                .when(has_panel, |this| this.aria_expanded(is_open))
                .debug_selector(move || format!("ruxtui-navigation-{index}"))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(space::XS)
                .h(ControlSize::Md.height())
                .px(ControlSize::PADDING)
                .rounded(radius)
                .text_token(text::BASE)
                .font_weight(weight::MEDIUM)
                .cursor_pointer()
                .when(is_open || item.current, |this| this.bg(muted.opacity(0.5)))
                .hover(|style| style.bg(muted))
                .when(focus::is_visible(handle, window), |this| {
                    this.child(focus::ring(colors.ring.opacity(0.5), radius))
                })
                .on_click(move |event, window, cx| {
                    if is_open {
                        click.set(None, cx);
                    } else if has_panel {
                        click.open(index, window, cx);
                    } else if let Some(on_click) = &on_click {
                        on_click(event, window, cx);
                    }
                })
                .on_mouse_move(move |_, window, cx| {
                    let another = pointer.opened.read(cx).is_some_and(|open| open != index);
                    if another && has_panel {
                        pointer.open(index, window, cx);
                    }
                })
                .child(item.label.clone())
                .when(has_panel, |this| {
                    let icon = if is_open {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    };
                    this.child(Icon::new(icon).size(rems(0.75)))
                });
            let (wrapper, bounds) = overlay::trigger(id, [button.into_any_element()], window, cx);
            let wrapper = wrapper.id(id.clone()).flex_none();
            if !is_open {
                children.push(wrapper.into_any_element());
                continue;
            }
            let panel = window.with_id(id.clone(), |window| {
                panel(
                    item.label,
                    item.links,
                    item.columns,
                    &content,
                    &behavior,
                    window,
                    cx,
                )
            });
            let outside = behavior.clone();
            let layer = overlay::popup(
                bounds,
                Placement::new(Side::Bottom, Align::Start),
                move |_, cx| outside.set(None, cx),
                panel,
            );
            children.push(wrapper.child(layer).into_any_element());
        }

        let keys = behavior;
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .items_center()
            .gap(rems(0.125))
            .on_key_down(move |event, window, cx| {
                let focused = keys.items.iter().position(|item| item.is_focused(window));
                let Some(focused) = focused else { return };
                match event.keystroke.key.as_str() {
                    "down" if has_panel[focused] && !event.keystroke.modifiers.modified() => {
                        keys.open(focused, window, cx);
                        cx.stop_propagation();
                    }
                    "up" | "down" => {}
                    _ => {
                        focus::rove(&keys.items, event, window, cx);
                    }
                }
            })
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press, size_of},
    };

    const PANEL: &str = "ruxtui-navigation-panel";

    type Clicks = Rc<RefCell<Vec<&'static str>>>;

    fn show(cx: &mut TestAppContext) -> (Clicks, &mut VisualTestContext) {
        let clicks = Clicks::default();
        let log = clicks.clone();
        let cx = draw(cx, move || {
            let handler = |name: &'static str| {
                let log = log.clone();
                move |_: &ClickEvent, _: &mut Window, _: &mut App| log.borrow_mut().push(name)
            };
            let link = |name: &'static str| NavigationLink::new(name).on_click(handler(name));
            div()
                .child(
                    NavigationMenu::new("menu", "Main")
                        .item(NavigationItem::new("Home").on_click(handler("home")))
                        .item(
                            NavigationItem::new("Library")
                                .columns(2)
                                .link(link("albums").description("Saved").icon(IconName::Disc))
                                .link(link("artists"))
                                .link(link("songs")),
                        )
                        .item(NavigationItem::new("Radio").link(link("live"))),
                )
                .child(Button::new("after", "After").on_click(handler("after")))
        });
        (clicks, cx)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds(PANEL).is_some()
    }

    #[gpui::test]
    fn an_item_without_links_is_a_link(cx: &mut TestAppContext) {
        let (clicks, cx) = show(cx);
        click(cx, "ruxtui-navigation-0");
        press(cx, "enter down");
        assert_eq!(clicks.take(), ["home", "home"]);
        let library = cx.debug_bounds("ruxtui-navigation-1").unwrap().center();
        cx.simulate_mouse_move(library, None, Modifiers::default());
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn the_keyboard_opens_a_panel_and_picks(cx: &mut TestAppContext) {
        let (clicks, cx) = show(cx);
        press(cx, "tab right enter");
        assert!(is_open(cx));
        press(cx, "down tab enter");
        assert_eq!(clicks.take(), ["songs"]);
        assert!(!is_open(cx));
        press(cx, "down");
        assert!(is_open(cx), "the item got the focus back");
        press(cx, "escape");
        assert!(!is_open(cx));
        press(cx, "tab enter");
        assert_eq!(clicks.take(), ["after"], "the row is one stop");
    }

    #[gpui::test]
    fn the_mouse_opens_and_moves_between_panels(cx: &mut TestAppContext) {
        let (clicks, cx) = show(cx);
        let radio = cx.debug_bounds("ruxtui-navigation-2").unwrap().center();
        cx.simulate_mouse_move(radio, None, Modifiers::default());
        assert!(!is_open(cx), "the pointer alone opens nothing");
        click(cx, "ruxtui-navigation-1");
        assert!(is_open(cx));
        assert_eq!(size_of(cx, PANEL).0, 480.);
        cx.simulate_mouse_move(radio, None, Modifiers::default());
        assert!(is_open(cx));
        assert_eq!(size_of(cx, PANEL).0, 240.);
        press(cx, "enter");
        assert_eq!(clicks.take(), ["live"], "the new panel has the focus");

        click(cx, "ruxtui-navigation-1");
        click(cx, "ruxtui-navigation-1");
        assert!(!is_open(cx));
        click(cx, "ruxtui-navigation-1");
        click(cx, "ruxtui-navigation-link-0");
        assert_eq!(clicks.take(), ["albums"]);
        assert!(!is_open(cx));
        click(cx, "ruxtui-navigation-1");
        cx.simulate_click(point(px(700.), px(500.)), Modifiers::default());
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn links_share_the_width_of_the_panel(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        click(cx, "ruxtui-navigation-1");
        cx.run_until_parked();
        let bounds = |cx: &mut VisualTestContext, selector| cx.debug_bounds(selector).unwrap();
        let first = bounds(cx, "ruxtui-navigation-link-0");
        let second = bounds(cx, "ruxtui-navigation-link-1");
        let third = bounds(cx, "ruxtui-navigation-link-2");
        assert_eq!(first.top(), second.top());
        assert_eq!(first.right(), second.left());
        assert_eq!(third.left(), first.left());
        assert!(third.top() >= first.bottom());
    }

    #[gpui::test]
    fn screen_readers_hear_where_the_user_is(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            NavigationMenu::new("menu", "Main")
                .item(NavigationItem::new("Home").current(true))
                .item(NavigationItem::new("Library").link(NavigationLink::new("Albums")))
        });
        press(cx, "tab right down");
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap();
        for expected in [
            "\"Navigation\"",
            "\"Home, current page\"",
            "\"Link\"",
            "\"Albums\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
    }

    #[test]
    #[should_panic(expected = "must have a column")]
    fn zero_columns_panic() {
        let _ = NavigationItem::new("Library").columns(0);
    }
}
