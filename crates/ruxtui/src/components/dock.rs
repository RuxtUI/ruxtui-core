use std::{collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, IntoElement, ParentElement, Pixels, Point,
    RenderOnce, Role, SharedString, StyleRefinement, Styled, Window, div, prelude::*, relative,
};

use super::{
    DocumentTab, DocumentTabMove, DocumentTabs, IconName, Resizable, ResizablePanel,
    document_tabs::{Docked, DraggedTab},
};
use crate::{ActiveTheme, tokens::space};

mod layout;

pub use layout::{DockLayout, DockSide};

/// Part of a group, from each edge, where a dropped panel makes a new group.
const EDGE: f32 = 0.25;

type ChangeHandler = Rc<dyn Fn(&DockLayout, &mut Window, &mut App)>;

/// Panel of a [`Dock`].
pub struct DockPanel {
    id: SharedString,
    title: SharedString,
    icon: Option<IconName>,
    closable: bool,
    children: Vec<AnyElement>,
}

impl DockPanel {
    /// Creates a panel. The [`DockLayout`] names it by its `id`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            closable: false,
            children: Vec::new(),
        }
    }

    /// Shows an icon before the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Lets the user close the panel. Open it again with [`DockLayout::open`].
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    fn tab(&self) -> DocumentTab {
        let mut tab = DocumentTab::new(self.id.clone(), self.title.clone());
        tab.permanent = !self.closable;
        match self.icon {
            Some(icon) => tab.icon(icon),
            None => tab,
        }
    }
}

impl ParentElement for DockPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Panels that the user arranges, as in a code editor: tabs that move between groups,
/// groups that split, and edges that resize.
///
/// Drag a tab to another row to put it there, or to an edge of a group to make a new group
/// on that side. With the keyboard, Alt+Shift and an arrow do the same: they split the
/// group, or take the panel to the group next to it when it is alone. The tabs have the
/// keys of [`DocumentTabs`](super::DocumentTabs), and the edges those of
/// [`Resizable`](super::Resizable).
///
/// It is controlled: the caller keeps the [`DockLayout`], and takes the new one in
/// [`on_change`](Self::on_change). A panel that is in the layout and not in
/// [`panels`](Self::panels) does not show. Only the panel on screen of each group is drawn,
/// so keep what the user types in the entities of the application.
///
/// It fills its container, which needs a height.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Dock, DockLayout, DockPanel};
/// let layout = DockLayout::row([
///     (30., DockLayout::tabs(["files"])),
///     (70., DockLayout::tabs(["editor", "preview"])),
/// ]);
/// Dock::new("workspace", "Workspace", layout)
///     .panels([
///         DockPanel::new("files", "Files").child("Files"),
///         DockPanel::new("editor", "Editor").child("Editor"),
///         DockPanel::new("preview", "Preview").closable(true).child("Preview"),
///     ])
///     .on_change(|layout, _window, _cx| println!("{layout:?}"));
/// ```
#[derive(IntoElement)]
pub struct Dock {
    id: ElementId,
    label: SharedString,
    layout: DockLayout,
    panels: Vec<DockPanel>,
    on_change: Option<ChangeHandler>,
    empty: Option<AnyElement>,
    style: StyleRefinement,
}

impl Dock {
    /// Creates a dock with this layout. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        layout: DockLayout,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            layout,
            panels: Vec::new(),
            on_change: None,
            empty: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds the panels, in any order. The layout says where each one goes.
    pub fn panels(mut self, panels: impl IntoIterator<Item = DockPanel>) -> Self {
        self.panels.extend(panels);
        self
    }

    /// Called with the new layout when the user opens, closes, moves or resizes something.
    pub fn on_change(
        mut self,
        handler: impl Fn(&DockLayout, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Shown while no panel is open.
    pub fn empty(mut self, content: impl IntoElement) -> Self {
        self.empty = Some(content.into_any_element());
        self
    }
}

impl Styled for Dock {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct State {
    /// Group and side under the dragged tab.
    over: Option<(usize, DockSide)>,
    /// Panel that moved with the keyboard, and takes the focus with it.
    moved: Option<SharedString>,
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    layout: Rc<DockLayout>,
    state: Entity<State>,
    on_change: Option<ChangeHandler>,
}

impl Behavior {
    fn change(&self, edit: impl FnOnce(&mut DockLayout), window: &mut Window, cx: &mut App) {
        let mut layout = (*self.layout).clone();
        edit(&mut layout);
        if let Some(on_change) = &self.on_change
            && layout != *self.layout
        {
            on_change(&layout, window, cx);
        }
    }

    fn drop_tab(
        &self,
        tab: &ElementId,
        group: usize,
        side: DockSide,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.set_over(None, cx);
        // A tab of another row of documents has nothing to do here.
        if let ElementId::Name(panel) = tab {
            self.change(|layout| layout.move_panel(panel, group, side), window, cx);
        }
    }

    /// Moves a panel with the keyboard.
    fn push(
        &self,
        panel: &SharedString,
        group: usize,
        alone: bool,
        side: DockSide,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (target, side) = if !alone {
            (Some(group), side)
        } else if let DockSide::Left | DockSide::Top = side {
            (group.checked_sub(1), DockSide::Center)
        } else {
            (
                Some(group + 1).filter(|group| *group < self.layout.group_count()),
                DockSide::Center,
            )
        };
        if let Some(target) = target {
            self.state
                .update(cx, |state, _| state.moved = Some(panel.clone()));
            self.change(|layout| layout.move_panel(panel, target, side), window, cx);
        }
    }

    fn set_over(&self, over: Option<(usize, DockSide)>, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            if state.over != over {
                state.over = over;
                cx.notify();
            }
        });
    }
}

/// Side of an area that a point is on.
fn side_at(point: Point<Pixels>, area: Bounds<Pixels>) -> DockSide {
    let x = (point.x - area.left()) / area.size.width.max(gpui::px(1.));
    let y = (point.y - area.top()) / area.size.height.max(gpui::px(1.));
    let edges = [
        (x, DockSide::Left),
        (1. - x, DockSide::Right),
        (y, DockSide::Top),
        (1. - y, DockSide::Bottom),
    ];
    let (distance, side) = edges
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((1., DockSide::Center));
    if distance < EDGE {
        side
    } else {
        DockSide::Center
    }
}

/// Shows where the dragged panel lands.
fn landing(side: DockSide, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let half = relative(0.5);
    div()
        .debug_selector(|| "ruxtui-dock-landing".into())
        .absolute()
        .map(|this| match side {
            DockSide::Center => this.inset_0(),
            DockSide::Left => this.top_0().bottom_0().left_0().w(half),
            DockSide::Right => this.top_0().bottom_0().right_0().w(half),
            DockSide::Top => this.top_0().left_0().right_0().h(half),
            DockSide::Bottom => this.bottom_0().left_0().right_0().h(half),
        })
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.colors.primary.opacity(0.5))
        .bg(theme.colors.primary.opacity(0.1))
}

/// Draws the layout from the root down.
struct Painter {
    behavior: Behavior,
    label: SharedString,
    panels: HashMap<SharedString, DockPanel>,
    groups: usize,
    moved: Option<SharedString>,
}

impl Painter {
    fn paint(&mut self, layout: &DockLayout, path: &[usize], cx: &App) -> AnyElement {
        match layout {
            DockLayout::Tabs { panels, selected } => {
                let group = self.groups;
                self.groups += 1;
                self.group(group, panels, *selected, cx)
            }
            DockLayout::Split { axis, parts } => {
                let (behavior, at) = (self.behavior.clone(), path.to_vec());
                let sizes: Vec<_> = parts.iter().map(|(size, _)| *size).collect();
                let panels: Vec<_> = parts
                    .iter()
                    .enumerate()
                    .map(|(index, (_, part))| {
                        let name = part
                            .panels()
                            .iter()
                            .find_map(|id| self.panels.get(id))
                            .map(|panel| panel.title.clone());
                        let path: Vec<_> = path.iter().copied().chain([index]).collect();
                        ResizablePanel::new(name.unwrap_or_default())
                            .child(self.paint(part, &path, cx))
                    })
                    .collect();
                let id = path
                    .iter()
                    .fold("split".to_owned(), |id, index| format!("{id}-{index}"));
                Resizable::new(SharedString::from(id), self.label.clone())
                    .axis(*axis)
                    .panels(panels)
                    .sizes(sizes)
                    .on_change(move |sizes, window, cx| {
                        behavior.change(|layout| layout.resize(&at, sizes), window, cx);
                    })
                    .into_any_element()
            }
        }
    }

    fn group(
        &mut self,
        group: usize,
        ids: &[SharedString],
        selected: usize,
        cx: &App,
    ) -> AnyElement {
        // A panel that the caller did not pass has no tab.
        let shown: Rc<[SharedString]> = ids
            .iter()
            .filter(|id| self.panels.contains_key(*id))
            .cloned()
            .collect();
        let open = ids
            .get(selected)
            .and_then(|id| shown.iter().position(|shown| shown == id))
            .or((!shown.is_empty()).then_some(0));
        let tabs: Vec<_> = shown.iter().map(|id| self.panels[id].tab()).collect();
        let content = open.and_then(|open| self.panels.remove(&shown[open]));

        let behavior = &self.behavior;
        let over = behavior
            .state
            .read(cx)
            .over
            .filter(|(over, _)| *over == group && cx.has_active_drag());
        let docked = Docked {
            adopt: {
                let behavior = behavior.clone();
                Rc::new(move |tab, window, cx| {
                    behavior.drop_tab(tab, group, DockSide::Center, window, cx);
                })
            },
            push: {
                let (behavior, shown, alone) = (behavior.clone(), shown.clone(), ids.len() == 1);
                Rc::new(move |index, side, window, cx| {
                    behavior.push(&shown[index], group, alone, side, window, cx);
                })
            },
            take_focus: open.is_some_and(|open| self.moved.as_ref() == Some(&shown[open])),
        };
        let (hover, land) = (behavior.clone(), behavior.clone());
        let area = div()
            .id("area")
            .debug_selector(move || format!("ruxtui-dock-area-{group}"))
            .relative()
            .size_full()
            .overflow_hidden()
            .on_drag_move::<DraggedTab>(move |event, _, cx| {
                let point = event.event.position;
                if event.bounds.contains(&point) {
                    hover.set_over(Some((group, side_at(point, event.bounds))), cx);
                } else if hover
                    .state
                    .read(cx)
                    .over
                    .is_some_and(|(over, _)| over == group)
                {
                    hover.set_over(None, cx);
                }
            })
            .on_drop::<DraggedTab>(move |dragged, window, cx| {
                if let Some((_, side)) = land.state.read(cx).over {
                    land.drop_tab(&dragged.tab, group, side, window, cx);
                }
            })
            .children(content.into_iter().flat_map(|panel| panel.children))
            .children(over.map(|(_, side)| landing(side, cx)));

        let (select, close, reorder) = (behavior.clone(), behavior.clone(), behavior.clone());
        let (opened, closed, moved) = (shown.clone(), shown.clone(), shown.clone());
        let mut tabs = DocumentTabs::new(("group", group), self.label.clone())
            .tabs(tabs)
            .selected(open)
            .on_change(move |index, window, cx| {
                select.change(|layout| layout.open(opened[*index].clone()), window, cx);
            })
            .on_close(move |index, window, cx| {
                close.change(|layout| layout.close(&closed[*index]), window, cx);
            })
            .on_reorder(move |change: &DocumentTabMove, window, cx| {
                let (from, to) = (&moved[change.from], &moved[change.to]);
                reorder.change(|layout| layout.reorder(group, from, to), window, cx);
            })
            .child(area);
        tabs.docked = Some(docked);
        tabs.h_full().p(space::XS).into_any_element()
    }
}

impl RenderOnce for Dock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "dock"), cx, |_, _| State::default());
        let moved = state.update(cx, |state, _| state.moved.take());
        let layout = Rc::new(self.layout);
        let mut painter = Painter {
            behavior: Behavior {
                layout: layout.clone(),
                state,
                on_change: self.on_change,
            },
            label: self.label.clone(),
            panels: self
                .panels
                .into_iter()
                .map(|panel| (panel.id.clone(), panel))
                .collect(),
            groups: 0,
            moved,
        };
        let content = if layout.panels().is_empty() {
            self.empty
        } else {
            Some(painter.paint(&layout, &[], cx))
        };
        let mut root = div()
            .id(self.id)
            .debug_selector(|| "ruxtui-dock".into())
            .role(Role::Group)
            .aria_label(self.label)
            .size_full();
        root.style().refine(&self.style);
        root.children(content)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};

    use super::*;
    use crate::components::testing::{click, draw, press, size_of};

    type Shared = Rc<RefCell<DockLayout>>;

    fn start() -> DockLayout {
        DockLayout::row([
            (50., DockLayout::tabs(["files", "search"])),
            (50., DockLayout::tabs(["code"])),
        ])
    }

    fn open(layout: DockLayout, cx: &mut TestAppContext) -> (Shared, &mut VisualTestContext) {
        let layout = Rc::new(RefCell::new(layout));
        let shared = layout.clone();
        let cx = draw(cx, move || {
            let changed = shared.clone();
            let panel = |id: &'static str| {
                DockPanel::new(id, id).child(div().debug_selector(move || id.into()).size_full())
            };
            let layout = shared.borrow().clone();
            div().w(px(600.)).h(px(400.)).child(
                Dock::new("dock", "Dock", layout)
                    .panels([
                        panel("files").icon(IconName::Folder),
                        panel("search").closable(true),
                        panel("code"),
                    ])
                    .empty(div().debug_selector(|| "empty".into()).size_full())
                    .on_change(move |layout, window, _| {
                        *changed.borrow_mut() = layout.clone();
                        window.refresh();
                    }),
            )
        });
        cx.run_until_parked();
        (layout, cx)
    }

    /// Middle of the tab with this position in a group. The groups are side by side.
    fn tab(group: f32, position: f32) -> Point<Pixels> {
        point(px(group * 300. + 40. + position * 70.), px(20.))
    }

    fn drag(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) {
        let button = MouseButton::Left;
        cx.simulate_mouse_down(from, button, Modifiers::default());
        for step in [from + point(px(6.), px(6.)), to, to + point(px(1.), px(0.))] {
            cx.simulate_mouse_move(step, button, Modifiers::default());
            cx.run_until_parked();
        }
    }

    fn release(at: Point<Pixels>, cx: &mut VisualTestContext) {
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn shows_the_open_panel_of_each_group(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        assert!(cx.debug_bounds("files").is_some());
        assert!(cx.debug_bounds("search").is_none());
        let (width, height) = size_of(cx, "code");
        assert!(width > 280. && height > 330., "{width} {height}");
        cx.simulate_click(tab(0., 1.6), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search").is_some());
        assert_eq!(layout.borrow().panels(), start().panels());
    }

    #[gpui::test]
    fn a_tab_dropped_on_an_edge_splits_the_group(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        let area = cx.debug_bounds("ruxtui-dock-area-1").expect("painted");
        let bottom = point(area.center().x, area.bottom() - px(10.));
        drag(tab(0., 0.), bottom, cx);
        let landing = cx.debug_bounds("ruxtui-dock-landing").expect("painted");
        assert_eq!(landing.size, size(area.size.width, area.size.height * 0.5));
        assert_eq!(landing.bottom(), area.bottom());
        release(bottom, cx);
        assert!(cx.debug_bounds("ruxtui-dock-landing").is_none());
        assert_eq!(
            *layout.borrow(),
            DockLayout::row([
                (50., DockLayout::tabs(["search"])),
                (
                    50.,
                    DockLayout::column([
                        (50., DockLayout::tabs(["code"])),
                        (50., DockLayout::tabs(["files"])),
                    ])
                ),
            ])
        );
    }

    #[gpui::test]
    fn a_tab_dropped_in_the_middle_or_on_a_row_joins_it(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        let middle = cx
            .debug_bounds("ruxtui-dock-area-1")
            .expect("painted")
            .center();
        drag(tab(0., 0.), middle, cx);
        release(middle, cx);
        assert_eq!(layout.borrow().panels(), ["search", "code", "files"]);
        assert_eq!(layout.borrow().group_count(), 2);
        drag(tab(0., 0.), tab(1., 1.), cx);
        release(tab(1., 1.), cx);
        assert_eq!(
            *layout.borrow(),
            DockLayout::Tabs {
                panels: ["code", "files", "search"].map(Into::into).into(),
                selected: 2
            }
        );
    }

    #[gpui::test]
    fn the_landing_goes_away_with_the_pointer(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        let middle = cx.debug_bounds("ruxtui-dock-area-1").unwrap().center();
        drag(tab(0., 0.), middle, cx);
        assert!(cx.debug_bounds("ruxtui-dock-landing").is_some());
        let outside = point(px(300.), px(500.));
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-dock-landing").is_none());
        release(outside, cx);
        assert_eq!(*layout.borrow(), start());
    }

    #[gpui::test]
    fn the_keyboard_moves_a_panel_and_keeps_the_focus(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        press(cx, "tab alt-shift-down");
        cx.run_until_parked();
        assert_eq!(layout.borrow().panels(), ["search", "files", "code"]);
        assert_eq!(layout.borrow().group_count(), 3);
        // Alone in its group, it goes to the ones next to it.
        press(cx, "alt-shift-right");
        cx.run_until_parked();
        assert_eq!(layout.borrow().panels(), ["search", "code", "files"]);
        assert_eq!(layout.borrow().group_count(), 2);
        press(cx, "alt-shift-up alt-shift-left");
        cx.run_until_parked();
        assert_eq!(layout.borrow().panels(), ["search", "files", "code"]);
        // There is nothing after the last group.
        let before = layout.borrow().clone();
        press(cx, "tab tab alt-shift-right");
        assert_eq!(*layout.borrow(), before);
    }

    #[gpui::test]
    fn tabs_keep_their_own_keys(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        press(cx, "tab ctrl-shift-pagedown");
        assert_eq!(layout.borrow().panels(), ["search", "files", "code"]);
        // Only one of them can be closed.
        press(cx, "delete");
        assert_eq!(layout.borrow().panels().len(), 3);
        press(cx, "left delete");
        assert_eq!(layout.borrow().panels(), ["files", "code"]);
    }

    #[gpui::test]
    fn edges_resize(cx: &mut TestAppContext) {
        let (layout, cx) = open(start(), cx);
        press(cx, "tab tab right");
        assert!(matches!(
            &*layout.borrow(),
            DockLayout::Split { parts, .. } if parts[0].0 == 55.
        ));
    }

    #[gpui::test]
    fn leaves_out_panels_that_do_not_exist(cx: &mut TestAppContext) {
        let (_, cx) = open(DockLayout::tabs(["other", "code"]), cx);
        assert!(cx.debug_bounds("code").is_some());
        let (_, cx) = open(DockLayout::tabs([""; 0]), cx);
        assert!(cx.debug_bounds("empty").is_some());
        click(cx, "empty");
    }

    #[test]
    fn the_closest_edge_wins() {
        let area = Bounds::new(point(px(100.), px(0.)), size(px(200.), px(100.)));
        let side = |x: f32, y: f32| side_at(point(px(x), px(y)), area);
        assert_eq!(side(110., 50.), DockSide::Left);
        assert_eq!(side(290., 50.), DockSide::Right);
        assert_eq!(side(200., 5.), DockSide::Top);
        assert_eq!(side(200., 95.), DockSide::Bottom);
        assert_eq!(side(200., 50.), DockSide::Center);
    }
}
