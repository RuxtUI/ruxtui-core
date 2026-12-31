use std::rc::Rc;

use gpui::{
    AnyElement, App, DefiniteLength, ElementId, FocusHandle, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StyleRefinement, Styled, Window, div, prelude::*, relative,
    transparent_black,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

const NAME_WIDTH: f32 = 0.4;

type ToggleHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Property of a [`PropertyGroup`]: its name and the control that changes it.
///
/// Add the control with `.child(...)`. It takes the width that is left. The name shows
/// next to it, so the control can leave its own out, as in
/// [`Switch::hide_label`](super::Switch::hide_label).
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{PropertyRow, Select};
/// PropertyRow::new("Align").child(Select::new("align", "Align").options(["Left", "Right"]));
/// ```
pub struct PropertyRow {
    name: SharedString,
    children: Vec<AnyElement>,
}

impl PropertyRow {
    /// Creates a property without a control.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for PropertyRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Properties of a [`PropertyGrid`] that go together, under a title.
///
/// ```
/// # use ruxtui::{PropertyGroup, PropertyRow};
/// PropertyGroup::new("Layout")
///     .open(true)
///     .rows([PropertyRow::new("Width"), PropertyRow::new("Height")]);
/// ```
pub struct PropertyGroup {
    title: SharedString,
    open: bool,
    rows: Vec<PropertyRow>,
}

impl PropertyGroup {
    /// Creates an empty group, which is open.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            open: true,
            rows: Vec::new(),
        }
    }

    /// Shows or hides the properties. They always show in a grid without
    /// [`on_toggle`](PropertyGrid::on_toggle).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Adds properties.
    pub fn rows(mut self, rows: impl IntoIterator<Item = PropertyRow>) -> Self {
        self.rows.extend(rows);
        self
    }
}

/// Properties of what is selected, as in the side panel of a visual editor.
///
/// Names go on the left and controls on the right, in lines that waste little space. Use
/// controls of the size [`Sm`](ControlSize::Sm). It is controlled: the caller keeps the
/// values and which groups are open.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{PropertyGrid, PropertyGroup, PropertyRow, Switch};
/// PropertyGrid::new("properties", "Properties")
///     .groups([PropertyGroup::new("Text").rows([
///         PropertyRow::new("Bold").child(Switch::new("bold", "Bold").hide_label(true)),
///     ])])
///     .on_toggle(|group, _window, _cx| println!("open or close {group}"));
/// ```
#[derive(IntoElement)]
pub struct PropertyGrid {
    id: ElementId,
    label: SharedString,
    name_width: DefiniteLength,
    groups: Vec<PropertyGroup>,
    on_toggle: Option<ToggleHandler>,
    style: StyleRefinement,
}

impl PropertyGrid {
    /// Creates an empty grid. `label` is the name announced by screen readers. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            name_width: relative(NAME_WIDTH),
            groups: Vec::new(),
            on_toggle: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds groups.
    pub fn groups(mut self, groups: impl IntoIterator<Item = PropertyGroup>) -> Self {
        self.groups.extend(groups);
        self
    }

    /// Sets the width of the names. The default is 40% of the grid.
    pub fn name_width(mut self, width: impl Into<DefiniteLength>) -> Self {
        self.name_width = width.into();
        self
    }

    /// Lets the user open and close the groups. It is called with the position of one.
    pub fn on_toggle(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl Styled for PropertyGrid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn header(
    index: usize,
    title: SharedString,
    open: bool,
    toggle: Option<(ToggleHandler, FocusHandle)>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let colors = &cx.theme().colors;
    let header = div()
        .id("header")
        .debug_selector(move || format!("ruxtui-property-grid-header-{index}"))
        .flex()
        .items_center()
        .gap(space::XS)
        .h(ControlSize::default().height())
        .px(space::SM)
        .font_weight(weight::MEDIUM);
    let title = div().min_w_0().truncate().child(title.clone());
    let Some((on_toggle, focus)) = toggle else {
        return header.role(Role::Heading).child(title).into_any_element();
    };
    let icon = if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let (ring, hover) = (colors.ring, colors.muted);
    let focused = focus::is_visible(&focus, window);
    focus::track(header, &focus, cx)
        .relative()
        .role(Role::Button)
        .aria_expanded(open)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_click(move |_, window, cx| on_toggle(&index, window, cx))
        .child(Icon::new(icon).color(colors.muted_foreground))
        .child(title)
        .child(focus::inner_ring(if focused {
            ring
        } else {
            transparent_black()
        }))
        .into_any_element()
}

impl RenderOnce for PropertyGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name_width = self.name_width;
        let on_toggle = self.on_toggle;
        let border = cx.theme().colors.border;
        let muted = cx.theme().colors.muted_foreground;

        let groups: Vec<_> = self
            .groups
            .into_iter()
            .enumerate()
            .map(|(index, group)| {
                let toggle = on_toggle.clone().map(|on_toggle| {
                    let id = (self.id.clone(), format!("group-{index}")).into();
                    (on_toggle, focus::handle(&id, window, cx))
                });
                let open = group.open || toggle.is_none();
                let header = header(index, group.title.clone(), open, toggle, window, cx);
                let rows = group.rows.into_iter().enumerate().map(|(place, row)| {
                    let selector = row.name.clone();
                    div()
                        .id(place)
                        .role(Role::Group)
                        .aria_label(row.name.clone())
                        .debug_selector(move || format!("ruxtui-property-grid-{selector}"))
                        .flex()
                        .items_center()
                        .min_h(ControlSize::Sm.height())
                        .child(
                            div()
                                .flex_none()
                                .w(name_width)
                                .pr(space::SM)
                                .truncate()
                                .text_color(muted)
                                .child(row.name),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap(space::SM)
                                .children(row.children),
                        )
                });
                div()
                    .id(("group", index))
                    .role(Role::Group)
                    .aria_label(group.title)
                    .flex()
                    .flex_col()
                    .when(index > 0, |this| this.border_t_1().border_color(border))
                    .child(header)
                    .when(open, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(space::SM)
                                .px(space::SM)
                                .pt(space::XS)
                                .pb(space::MD)
                                .children(rows),
                        )
                    })
            })
            .collect();

        let mut root = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .text_token(text::BASE);
        root.style().refine(&self.style);
        root.children(groups)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press},
    };

    type Open = Rc<RefCell<[bool; 2]>>;

    fn open(cx: &mut TestAppContext, can_toggle: bool) -> (Open, &mut VisualTestContext) {
        let open: Open = Rc::new(RefCell::new([true, false]));
        let state = open.clone();
        let cx = draw(cx, move || {
            let (current, state) = (*state.borrow(), state.clone());
            PropertyGrid::new("properties", "Properties")
                .w(px(300.))
                .name_width(px(100.))
                .groups([
                    PropertyGroup::new("Layout").open(current[0]).rows([
                        PropertyRow::new("Width").child(
                            div()
                                .debug_selector(|| "control".into())
                                .flex_1()
                                .child(Button::new("width", "120")),
                        ),
                        PropertyRow::new("A name that does not fit in its column"),
                    ]),
                    PropertyGroup::new("Text")
                        .open(current[1])
                        .rows([PropertyRow::new("Font")]),
                ])
                .when(can_toggle, |this| {
                    this.on_toggle(move |index, window, _| {
                        let group = &mut state.borrow_mut()[*index];
                        *group = !*group;
                        window.refresh();
                    })
                })
        });
        (open, cx)
    }

    #[gpui::test]
    fn groups_open_and_close(cx: &mut TestAppContext) {
        let (open, cx) = open(cx, true);
        assert!(cx.debug_bounds("ruxtui-property-grid-Font").is_none());
        click(cx, "ruxtui-property-grid-header-1");
        assert!(cx.debug_bounds("ruxtui-property-grid-Font").is_some());
        press(cx, "enter");
        assert_eq!(*open.borrow(), [true, false]);
        press(cx, "shift-tab shift-tab space");
        assert_eq!(*open.borrow(), [false, false]);
        assert!(cx.debug_bounds("ruxtui-property-grid-Width").is_none());
    }

    #[gpui::test]
    fn everything_shows_when_groups_cannot_close(cx: &mut TestAppContext) {
        let (open, cx) = open(cx, false);
        assert!(cx.debug_bounds("ruxtui-property-grid-Font").is_some());
        click(cx, "ruxtui-property-grid-header-1");
        assert_eq!(*open.borrow(), [true, false]);
    }

    #[gpui::test]
    fn controls_line_up_after_the_names(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, true);
        let row = cx.debug_bounds("ruxtui-property-grid-Width").unwrap();
        let control = cx.debug_bounds("control").unwrap();
        assert_eq!(control.left(), row.left() + px(100.));
        assert_eq!(control.right(), row.right());
        let long = "ruxtui-property-grid-A name that does not fit in its column";
        let long = cx.debug_bounds(long).unwrap();
        assert!(long.size.height < px(40.), "the name takes one line");
    }
}
