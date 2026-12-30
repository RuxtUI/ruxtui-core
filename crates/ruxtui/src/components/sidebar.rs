use std::{panic::Location, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, CursorStyle, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Rems, RenderOnce, Role,
    SharedString, Stateful, Styled, Window,
    accesskit::{AriaCurrent, Node},
    div,
    prelude::*,
    px, rems, transparent_black,
};

use super::{
    Badge, Button, ButtonVariant, Icon, IconName, MenuEntry, MenuList, ScrollArea, Tooltip, focus,
    menu::Menu,
    overlay::{self, Align, Placement, Side},
    presence,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Width in rems: 256px, and 48px for the column of icons.
const WIDTH: f32 = 16.;
const ICONS_WIDTH: f32 = 3.;
const DURATION: Duration = Duration::from_millis(200);
/// Height in rems of the label of a group.
const GROUP_LABEL_HEIGHT: f32 = 2.;
const ICON_SIZE: Rems = rems(1.);
/// 8px with the border.
const ITEM_PADDING: f32 = 7.;
/// Puts the line of the nested items under the middle of the icon above them.
const NESTED_MARGIN_LEFT: Rems = rems(0.9375);
const NESTED_MARGIN_RIGHT: Rems = rems(0.8125);

type ChangeHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Column with the navigation of an application.
///
/// It fills the height of its container. The groups scroll between the header and the
/// footer.
///
/// It is controlled: the caller keeps whether it is collapsed, and usually changes it
/// with a [`SidebarTrigger`]. Collapsed, it is a column of icons with the labels in
/// tooltips. The header and the footer stay, so give them content that fits in 32px then.
///
/// Tab reaches every item, and screen readers announce the active one as current.
///
/// ```
/// # use ruxtui::{IconName, Sidebar, SidebarGroup, SidebarItem};
/// Sidebar::new("navigation", "Main").groups([SidebarGroup::new("Workspace").items([
///     SidebarItem::new("inbox", "Inbox")
///         .icon(IconName::Inbox)
///         .active(true)
///         .on_click(|_, _window, _cx| println!("inbox")),
///     SidebarItem::new("settings", "Settings")
///         .icon(IconName::Settings)
///         .open(true)
///         .on_change(|open, _window, _cx| println!("{open}"))
///         .items([SidebarItem::new("members", "Members")]),
/// ])]);
/// ```
#[derive(IntoElement)]
pub struct Sidebar {
    id: ElementId,
    label: SharedString,
    collapsed: bool,
    right_side: bool,
    header: Option<AnyElement>,
    groups: Vec<SidebarGroup>,
    footer: Option<AnyElement>,
}

impl Sidebar {
    /// Creates an empty sidebar for the left side. Screen readers announce `label`. The
    /// `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            collapsed: false,
            right_side: false,
            header: None,
            groups: Vec::new(),
            footer: None,
        }
    }

    /// Sets whether it only shows icons.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Set it when the sidebar is to the right of the content. Its border, tooltips and
    /// menus then go to the left.
    pub fn right_side(mut self, right_side: bool) -> Self {
        self.right_side = right_side;
        self
    }

    /// Content that stays above the groups.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Sets the groups of items.
    pub fn groups(mut self, groups: impl IntoIterator<Item = SidebarGroup>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }

    /// Content that stays below the groups.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
}

/// Labelled group of items in a [`Sidebar`].
///
/// ```
/// # use ruxtui::{SidebarGroup, SidebarItem};
/// SidebarGroup::new("Projects").items([SidebarItem::new("website", "Website")]);
/// ```
pub struct SidebarGroup {
    label: SharedString,
    items: Vec<SidebarItem>,
}

impl SidebarGroup {
    /// Creates an empty group.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
        }
    }

    /// Sets the items.
    pub fn items(mut self, items: impl IntoIterator<Item = SidebarItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }
}

/// Item of a [`Sidebar`], which opens a page or shows the items nested in it.
///
/// ```
/// # use ruxtui::{Badge, BadgeVariant, IconName, SidebarItem};
/// SidebarItem::new("inbox", "Inbox")
///     .icon(IconName::Inbox)
///     .badge(Badge::new("12").variant(BadgeVariant::Outline))
///     .active(true)
///     .on_click(|_, _window, _cx| println!("inbox"));
/// ```
pub struct SidebarItem {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    badge: Option<Badge>,
    active: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    items: Vec<SidebarItem>,
    open: bool,
    on_change: Option<ChangeHandler>,
}

impl SidebarItem {
    /// Creates an item. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            active: false,
            disabled: false,
            on_click: None,
            items: Vec::new(),
            open: false,
            on_change: None,
        }
    }

    /// Shows an icon before the label. Without one, a collapsed sidebar shows the first
    /// letter of the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows a badge after the label, such as a count. A collapsed sidebar hides it, but
    /// screen readers still announce it.
    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// Marks the current page. While the item is hidden in another one, that one shows it.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called on click, or on Enter or Space while focused. An item with nested items
    /// opens or closes them instead.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Nests items in this one. A collapsed sidebar shows them in a menu.
    pub fn items(mut self, items: impl IntoIterator<Item = SidebarItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Sets whether the nested items show.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with the new value when the user opens or closes the nested items.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    fn contains_active(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.active || item.contains_active())
    }

    fn menu(&self) -> MenuList {
        MenuList::new().items(self.items.iter().map(|item| {
            let entry = if item.items.is_empty() {
                MenuEntry::radio(item.label.clone(), item.active)
            } else {
                MenuEntry::submenu(item.label.clone(), item.menu())
            };
            let entry = match item.icon {
                Some(icon) => entry.icon(icon),
                None => entry,
            };
            let entry = entry.disabled(item.disabled);
            match item.on_click.clone() {
                Some(handler) => {
                    entry.on_click(move |event, window, cx| handler(event, window, cx))
                }
                None => entry,
            }
        }))
    }
}

/// Button that collapses and expands a [`Sidebar`].
///
/// It is controlled, like the sidebar: give both the same value.
///
/// ```
/// # use ruxtui::SidebarTrigger;
/// SidebarTrigger::new("toggle", "Toggle sidebar")
///     .collapsed(false)
///     .on_change(|collapsed, _window, _cx| println!("{collapsed}"));
/// ```
#[derive(IntoElement)]
pub struct SidebarTrigger {
    id: ElementId,
    label: SharedString,
    collapsed: bool,
    right_side: bool,
    on_change: Option<ChangeHandler>,
}

impl SidebarTrigger {
    /// Creates a button for an expanded sidebar. Screen readers announce `label`. The
    /// `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            collapsed: false,
            right_side: false,
            on_change: None,
        }
    }

    /// Sets whether the sidebar is collapsed.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Set it when the sidebar is to the right of the content, which changes the icon.
    pub fn right_side(mut self, right_side: bool) -> Self {
        self.right_side = right_side;
        self
    }

    /// Called with the new value when the user collapses or expands the sidebar.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for SidebarTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let next = !self.collapsed;
        let icon = if self.right_side {
            IconName::PanelRight
        } else {
            IconName::PanelLeft
        };
        let mut button = Button::icon_only(self.id, self.label, icon)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            // A ghost button that has something open is filled.
            .bg(transparent_black());
        button.expanded = Some(!self.collapsed);
        match self.on_change {
            Some(handler) => button.on_click(move |_, window, cx| handler(&next, window, cx)),
            None => button,
        }
    }
}

/// What the items need to know about their sidebar.
#[derive(Clone, Copy)]
struct Column {
    collapsed: bool,
    /// How wide it is: 0 shows only icons and 1 shows everything.
    shown: f32,
    /// Side where tooltips and menus open.
    side: Side,
}

impl Column {
    /// The focus handles are made here and not in an element of its own, whose place in
    /// the tree would change with the tooltip and lose the focus.
    fn item(
        self,
        item: SidebarItem,
        size: ControlSize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let is_parent = !item.items.is_empty();
        let is_open = is_parent && item.open && !self.collapsed;
        let is_filled = item.active || (!is_open && item.contains_active());
        let menu = (is_parent && self.collapsed && !item.disabled)
            .then(|| Menu::new(&item.id, item.menu(), window, cx));
        let menu_is_open = menu.as_ref().is_some_and(|menu| menu.is_open(cx));
        let focus = focus::handle(&item.id, window, cx);
        let focus_visible = !item.disabled && focus::is_visible(&focus, window);

        let on_click = if let Some(menu) = menu.clone() {
            Some(Rc::new(move |event: &_, window: &mut _, cx: &mut _| {
                menu.toggle(event, window, cx);
            }) as ClickHandler)
        } else if is_parent {
            item.on_change.map(|handler| {
                Rc::new(move |_: &_, window: &mut _, cx: &mut _| handler(&!is_open, window, cx))
                    as ClickHandler
            })
        } else {
            item.on_click
        };

        let theme = cx.theme();
        let colors = &theme.colors;
        let (accent, radius) = (colors.muted, theme.radius_sm());
        let selector = item.label.clone();
        let row = div()
            .id(item.id.clone())
            .role(if is_parent { Role::Button } else { Role::Link })
            .aria_label(item.label.clone())
            .when(is_parent, |this| {
                this.aria_expanded(is_open || menu_is_open)
            })
            .when_some(item.badge.as_ref(), |this, badge| {
                this.aria_description(badge.label.clone())
            })
            .debug_selector(move || format!("ruxtui-sidebar-{selector}"))
            .relative()
            .flex()
            .items_center()
            .h(size.height())
            .px(px(ITEM_PADDING))
            .rounded(radius)
            .border_1()
            .border_color(transparent_black())
            .when(is_filled, |this| {
                this.bg(accent).font_weight(weight::MEDIUM)
            })
            .map(|this| {
                if item.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                focus::track(this, &focus, cx)
                    .cursor_pointer()
                    .hover(|style| style.bg(accent))
                    .when_some(on_click, |this, handler| {
                        this.on_click(move |event, window, cx| handler(event, window, cx))
                    })
            })
            .child(self.content(&item.label, item.icon, item.badge, is_parent, is_open))
            .when(focus_visible, |this| {
                // The next item would cover a ring around this one.
                this.child(focus::inner_ring(colors.ring).rounded(radius))
            });
        let row = if item.active {
            CurrentPage(row.aria_selected(true)).into_any_element()
        } else {
            row.into_any_element()
        };
        // The open menu already says what the item is.
        let row = if self.collapsed && !menu_is_open {
            Tooltip::new((item.id.clone(), "tooltip"), item.label.clone())
                .side(self.side)
                .child(row)
                .into_any_element()
        } else {
            row
        };
        let row = match menu {
            Some(menu) => {
                let (wrapper, bounds) = overlay::trigger(&item.id, [row], window, cx);
                let placement = Placement::new(self.side, Align::Start);
                wrapper
                    .children(menu.layer(bounds, placement, item.label.clone(), window, cx))
                    .into_any_element()
            }
            None => row,
        };

        let nested = is_open.then(|| {
            let rows: Vec<_> = item
                .items
                .into_iter()
                .map(|item| self.item(item, ControlSize::Sm, window, cx))
                .collect();
            div()
                .id((item.id.clone(), "items"))
                .role(Role::List)
                .aria_label(item.label)
                .flex()
                .flex_col()
                .gap(space::XS)
                .ml(NESTED_MARGIN_LEFT)
                .mr(NESTED_MARGIN_RIGHT)
                .px(ControlSize::PADDING)
                .py(px(2.))
                .border_l_1()
                .border_color(cx.theme().colors.border)
                .children(rows)
        });
        div()
            .id((item.id, "item"))
            .role(Role::ListItem)
            .child(row)
            .children(nested)
            .into_any_element()
    }

    /// Clipped apart from the row, whose focus ring goes over the border.
    fn content(
        self,
        label: &SharedString,
        icon: Option<IconName>,
        badge: Option<Badge>,
        is_parent: bool,
        is_open: bool,
    ) -> Div {
        let content = div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .items_center()
            .gap(space::SM);
        let content = match icon {
            Some(icon) => content.child(Icon::new(icon).size(ICON_SIZE)),
            None if self.shown == 0. => {
                let first = label.chars().next().map(String::from).unwrap_or_default();
                content.child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .w(ICON_SIZE)
                        .child(first),
                )
            }
            None => content,
        };
        if self.shown == 0. {
            return content;
        }
        let chevron = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        content.child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(space::SM)
                .opacity(self.shown)
                .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                .children(badge)
                .when(is_parent, |this| this.child(Icon::new(chevron))),
        )
    }

    fn group(
        self,
        index: usize,
        group: SidebarGroup,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let rows: Vec<_> = group
            .items
            .into_iter()
            .map(|item| self.item(item, ControlSize::Md, window, cx))
            .collect();
        div()
            .id(index)
            .role(Role::List)
            .aria_label(group.label.clone())
            .flex()
            .flex_col()
            .p(space::SM)
            .when(self.shown > 0., |this| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(rems(GROUP_LABEL_HEIGHT * self.shown))
                        .overflow_hidden()
                        .px(space::SM)
                        .opacity(self.shown)
                        .text_token(text::XS)
                        .font_weight(weight::MEDIUM)
                        .text_color(cx.theme().sidebar_label())
                        .child(div().truncate().child(group.label)),
                )
            })
            .children(rows)
    }
}

impl RenderOnce for Sidebar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let column = Column {
            collapsed: self.collapsed,
            shown: presence::progress(DURATION, &self.id, !self.collapsed, window, cx),
            side: if self.right_side {
                Side::Left
            } else {
                Side::Right
            },
        };
        let groups: Vec<_> = self
            .groups
            .into_iter()
            .enumerate()
            .map(|(index, group)| column.group(index, group, window, cx))
            .collect();
        let edge = |content: AnyElement| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .p(space::SM)
                .child(content)
        };
        let theme = cx.theme();

        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.label.clone())
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .w(rems(ICONS_WIDTH + (WIDTH - ICONS_WIDTH) * column.shown))
            .overflow_hidden()
            .bg(theme.sidebar_fill())
            .text_color(theme.colors.foreground)
            .text_token(text::BASE)
            .children(self.header.map(edge))
            .child(
                ScrollArea::new("content", self.label)
                    .flex_1()
                    .children(groups),
            )
            .children(self.footer.map(edge))
            // Over the content and not around it, so that 48px fit an item and its margins.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(1.))
                    .map(|this| match column.side {
                        Side::Left => this.left_0(),
                        _ => this.right_0(),
                    })
                    .bg(theme.colors.border),
            )
    }
}

/// GPUI has no builder for `aria-current`. This element is a `div` that also writes it.
/// The `div` is selected too, because AccessKit only passes `aria-current` on Windows.
struct CurrentPage(Stateful<Div>);

impl Element for CurrentPage {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.0)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.0.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0
            .prepaint(id, inspector_id, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.0.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut Node) {
        self.0.write_a11y_info(node);
        node.set_aria_current(AriaCurrent::Page);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::components::testing::{click, draw, press, size_of, wait};

    const HEIGHT: f32 = 400.;

    #[derive(Clone, Default)]
    struct State {
        collapsed: Rc<Cell<bool>>,
        open: Rc<Cell<bool>>,
        right_side: bool,
        opened: Rc<RefCell<Vec<&'static str>>>,
    }

    impl State {
        fn page(&self, name: &'static str) -> SidebarItem {
            let opened = self.opened.clone();
            SidebarItem::new(name, name).on_click(move |_, _, _| opened.borrow_mut().push(name))
        }

        fn sidebar(&self) -> Sidebar {
            let open = self.open.clone();
            let team = SidebarItem::new("team", "Team")
                .icon(IconName::Users)
                .open(self.open.get())
                .on_change(move |value, window, _| {
                    open.set(*value);
                    window.refresh();
                })
                .items([
                    self.page("Members").active(true),
                    self.page("Roles").icon(IconName::Shield),
                    self.page("Billing").disabled(true),
                    SidebarItem::new("more", "More").items([self.page("Audit log")]),
                ]);
            Sidebar::new("navigation", "Main")
                .collapsed(self.collapsed.get())
                .right_side(self.right_side)
                .header(div().debug_selector(|| "header".into()).h(px(32.)))
                .footer(div().debug_selector(|| "footer".into()).h(px(32.)))
                .groups([
                    SidebarGroup::new("Workspace").items([
                        self.page("Inbox")
                            .icon(IconName::Inbox)
                            .badge(Badge::new("12 unread")),
                        self.page("Drafts"),
                        self.page("Archive").disabled(true),
                    ]),
                    SidebarGroup::new("Company").items([team]),
                ])
        }

        fn set_collapsed(&self, collapsed: bool, cx: &mut VisualTestContext) {
            self.collapsed.set(collapsed);
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }

        fn opened(&self) -> Vec<&'static str> {
            self.opened.take()
        }
    }

    fn show(cx: &mut TestAppContext, state: State) -> (State, &mut VisualTestContext) {
        let shared = state.clone();
        let cx = draw(cx, move || {
            div()
                .flex()
                .h(px(HEIGHT))
                .when(shared.right_side, |this| this.pl(px(500.)))
                .child(shared.sidebar())
        });
        (state, cx)
    }

    fn collapsed() -> State {
        State {
            collapsed: Rc::new(Cell::new(true)),
            ..State::default()
        }
    }

    fn width(cx: &mut VisualTestContext) -> f32 {
        size_of(cx, "header").0 + 16.
    }

    fn hover(cx: &mut VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).expect("painted").center();
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.run_until_parked();
    }

    fn a11y_tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn matches_the_measurements_of_shadcn(cx: &mut TestAppContext) {
        let (state, cx) = show(cx, State::default());
        state.open.set(true);
        state.set_collapsed(false, cx);
        assert_eq!(width(cx), 256.);
        assert_eq!(size_of(cx, "ruxtui-sidebar-Inbox"), (240., 32.));
        assert_eq!(size_of(cx, "ruxtui-sidebar-Members").1, 28.);
        let header = cx.debug_bounds("header").unwrap();
        let first = cx.debug_bounds("ruxtui-sidebar-Inbox").unwrap();
        let second = cx.debug_bounds("ruxtui-sidebar-Drafts").unwrap();
        assert_eq!(first.top() - header.bottom(), px(8. + 8. + 32.));
        assert_eq!(second.top(), first.bottom());
        let nested = cx.debug_bounds("ruxtui-sidebar-Members").unwrap();
        assert_eq!(nested.left(), first.left() + px(15. + 1. + 10.));
        let footer = cx.debug_bounds("footer").unwrap();
        assert_eq!(footer.bottom(), px(HEIGHT - 8.));

        let (_, cx) = show(cx, collapsed());
        assert_eq!(width(cx), 48.);
        assert_eq!(size_of(cx, "ruxtui-sidebar-Inbox"), (32., 32.));
        assert_eq!(size_of(cx, "ruxtui-sidebar-Drafts"), (32., 32.));
    }

    #[gpui::test]
    fn changes_its_width_gradually(cx: &mut TestAppContext) {
        let (state, cx) = show(cx, State::default());
        assert_eq!(width(cx), 256., "it does not grow when the window opens");
        state.set_collapsed(true, cx);
        wait(cx, 30);
        let halfway = width(cx);
        assert!(halfway > 48. && halfway < 256., "{halfway}");
        wait(cx, 200);
        assert_eq!(width(cx), 48.);
        state.set_collapsed(false, cx);
        wait(cx, 200);
        assert_eq!(width(cx), 256.);
    }

    #[gpui::test]
    fn changes_its_width_at_once_with_reduced_motion(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (state, cx) = show(cx, State::default());
        state.set_collapsed(true, cx);
        assert_eq!(width(cx), 48.);
    }

    #[gpui::test]
    fn mouse_and_keyboard_open_pages(cx: &mut TestAppContext) {
        let (state, cx) = show(cx, State::default());
        click(cx, "ruxtui-sidebar-Drafts");
        click(cx, "ruxtui-sidebar-Archive");
        assert_eq!(state.opened(), ["Drafts"]);
        cx.update(|window, cx| window.blur(cx));
        press(cx, "tab enter tab space");
        assert_eq!(state.opened(), ["Inbox", "Drafts"]);
        // Skips the disabled item.
        press(cx, "tab enter");
        assert!(state.open.get());
        press(cx, "tab enter tab enter");
        assert_eq!(state.opened(), ["Members", "Roles"]);
        click(cx, "ruxtui-sidebar-Team");
        assert!(!state.open.get());
        assert!(cx.debug_bounds("ruxtui-sidebar-Members").is_none());
    }

    #[gpui::test]
    fn the_focus_survives_collapsing(cx: &mut TestAppContext) {
        let (state, cx) = show(cx, State::default());
        press(cx, "tab tab");
        state.set_collapsed(true, cx);
        wait(cx, 200);
        press(cx, "enter");
        state.set_collapsed(false, cx);
        press(cx, "enter");
        assert_eq!(state.opened(), ["Drafts", "Drafts"]);
    }

    #[gpui::test]
    fn icons_have_tooltips_beside_them(cx: &mut TestAppContext) {
        let (state, cx) = show(cx, State::default());
        hover(cx, "ruxtui-sidebar-Inbox");
        assert!(cx.debug_bounds("ruxtui-tooltip").is_none());
        state.set_collapsed(true, cx);
        wait(cx, 200);
        hover(cx, "ruxtui-sidebar-Drafts");
        let item = cx.debug_bounds("ruxtui-sidebar-Drafts").unwrap();
        let tooltip = cx.debug_bounds("ruxtui-tooltip").unwrap();
        assert_eq!(tooltip.left(), item.right() + px(5.));
        assert!((tooltip.center().y - item.center().y).abs() <= px(1.));

        let right = State {
            right_side: true,
            ..collapsed()
        };
        let (_, cx) = show(cx, right);
        press(cx, "tab");
        let item = cx.debug_bounds("ruxtui-sidebar-Inbox").unwrap();
        let tooltip = cx.debug_bounds("ruxtui-tooltip").unwrap();
        assert!((item.left() - tooltip.right() - px(5.)).abs() <= px(1.));
    }

    #[gpui::test]
    fn a_collapsed_sidebar_shows_nested_items_in_a_menu(cx: &mut TestAppContext) {
        let (state, cx) = show(cx, collapsed());
        click(cx, "ruxtui-sidebar-Team");
        let item = cx.debug_bounds("ruxtui-sidebar-Team").unwrap();
        let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
        assert_eq!(menu.origin, item.top_right() + point(px(4.), px(0.)));
        assert!(cx.debug_bounds("ruxtui-tooltip").is_none());
        click(cx, "ruxtui-menu-0-1");
        assert_eq!(state.opened(), ["Roles"]);
        assert!(cx.debug_bounds("ruxtui-menu-0").is_none());

        press(cx, "enter down down right enter");
        assert_eq!(state.opened(), ["Audit log"], "it skips the disabled item");
        press(cx, "enter escape enter enter");
        assert_eq!(state.opened(), ["Members"], "focus is back on the item");
        assert!(!state.open.get());
    }

    #[gpui::test]
    fn screen_readers_get_the_structure_and_the_current_page(cx: &mut TestAppContext) {
        let state = State::default();
        state.open.set(true);
        let (state, cx) = show(cx, state);
        let tree = a11y_tree(cx);
        for expected in [
            "\"Navigation\"",
            "\"List\"",
            "\"ListItem\"",
            "\"Link\"",
            "\"Workspace\"",
            "\"12 unread\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
        assert!(tree.contains("\"Members\""));
        state.set_collapsed(true, cx);
        wait(cx, 200);
        let tree = a11y_tree(cx);
        assert!(tree.contains("\"Inbox\"") && tree.contains("\"12 unread\""));
        assert!(!tree.contains("\"Members\""));
    }

    #[test]
    fn the_active_item_is_the_current_page() {
        let item = CurrentPage(div().id("inbox").role(Role::Link).aria_selected(true));
        let mut node = Node::new(item.a11y_role().unwrap());
        item.write_a11y_info(&mut node);
        assert_eq!(node.role(), Role::Link);
        assert_eq!(node.aria_current(), Some(AriaCurrent::Page));
        assert_eq!(node.is_selected(), Some(true));
    }

    #[test]
    fn an_item_stands_for_the_active_one_inside() {
        let item = |active| SidebarItem::new("page", "Page").active(active);
        let parent = |active| item(false).items([item(false).items([item(active)])]);
        assert!(parent(true).contains_active());
        assert!(!parent(false).contains_active());
    }

    #[gpui::test]
    fn many_items_scroll_between_the_header_and_the_footer(cx: &mut TestAppContext) {
        let opened = Rc::new(Cell::new(0));
        let last = opened.clone();
        let cx = draw(cx, move || {
            let items = (0..30_usize).map(|index| {
                let opened = opened.clone();
                SidebarItem::new(("page", index), format!("Page {index}"))
                    .on_click(move |_, _, _| opened.set(index))
            });
            div().h(px(HEIGHT)).child(
                Sidebar::new("navigation", "Main")
                    .footer(div().debug_selector(|| "footer".into()).h(px(32.)))
                    .groups([SidebarGroup::new("Pages").items(items)]),
            )
        });
        let footer = cx.debug_bounds("footer").unwrap();
        assert_eq!(footer.bottom(), px(HEIGHT - 8.));
        press(cx, "shift-tab enter");
        assert_eq!(last.get(), 29);
        let item = cx.debug_bounds("ruxtui-sidebar-Page 29").unwrap();
        assert!(item.bottom() <= footer.top(), "Tab scrolls to it");
    }

    #[gpui::test]
    fn the_trigger_collapses_and_expands(cx: &mut TestAppContext) {
        let collapsed = Rc::new(Cell::new(false));
        let state = collapsed.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            SidebarTrigger::new("toggle", "Toggle sidebar")
                .collapsed(state.get())
                .right_side(true)
                .on_change(move |collapsed, window, _| {
                    state.set(*collapsed);
                    window.refresh();
                })
        });
        assert_eq!(size_of(cx, "subject"), (28., 28.));
        assert!(a11y_tree(cx).contains("\"Toggle sidebar\""));
        click(cx, "subject");
        assert!(collapsed.get());
        press(cx, "enter");
        assert!(!collapsed.get());

        let cx = draw(cx, || SidebarTrigger::new("toggle", "Toggle sidebar"));
        click(cx, "subject");
    }
}
