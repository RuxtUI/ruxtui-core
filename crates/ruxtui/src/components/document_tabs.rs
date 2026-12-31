use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, Axis, Div, ElementId, Entity, EntityId, FocusHandle, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StyleRefinement, Styled, Window, canvas, div, prelude::*, px, rems,
};

use super::{
    DockSide, Icon, IconName, drag::DragPreview, focus, scroll_area::shift_into_view, tabs,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Longest tab, in rem. A longer title is cut.
const MAX_WIDTH: f32 = 12.5;
const DOT: f32 = 8.;
const DROP_LINE: f32 = 2.;
/// Distance from an end of the row in which a dragged tab scrolls it.
const DRAG_SCROLL_EDGE: f32 = 24.;
/// Distance that a dragged tab scrolls the row in one frame.
const DRAG_SCROLL_STEP: f32 = 6.;
/// Names the parts of a tab that react to the pointer over any of it.
const GROUP: &str = "ruxtui-document-tab";

type IndexHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type ReorderHandler = Rc<dyn Fn(&DocumentTabMove, &mut Window, &mut App)>;
type AdoptHandler = Rc<dyn Fn(&ElementId, &mut Window, &mut App)>;
type PushHandler = Rc<dyn Fn(usize, DockSide, &mut Window, &mut App)>;

/// What a [`Dock`](super::Dock) adds to the row of each group.
#[derive(Clone)]
pub(super) struct Docked {
    /// Takes a tab dropped from another row.
    pub adopt: AdoptHandler,
    /// Moves a tab out of the row with the keyboard, by its index in the list of the caller.
    pub push: PushHandler,
    /// Whether the selected tab takes the focus, because it has just moved here.
    pub take_focus: bool,
}

/// One open document of a [`DocumentTabs`].
///
/// ```
/// # use ruxtui::{DocumentTab, IconName};
/// DocumentTab::new("src/main.rs", "main.rs")
///     .icon(IconName::FileCode)
///     .unsaved(true);
/// ```
pub struct DocumentTab {
    id: ElementId,
    title: SharedString,
    icon: Option<IconName>,
    unsaved: bool,
    pinned: bool,
    /// Whether a [`Dock`](super::Dock) keeps it open.
    pub(super) permanent: bool,
}

impl DocumentTab {
    /// Creates a tab. The `id` names the document, such as its path: it must be unique
    /// in the row and stay the same when the tab moves.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            unsaved: false,
            pinned: false,
            permanent: false,
        }
    }

    /// Shows an icon before the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows a dot for changes that are not saved yet. Screen readers announce it.
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }

    /// Keeps the tab before the ones that are not pinned, without a close button.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    fn announcement(&self) -> String {
        let pinned = if self.pinned { ", pinned" } else { "" };
        let unsaved = if self.unsaved {
            ", unsaved changes"
        } else {
            ""
        };
        format!("{}{pinned}{unsaved}", self.title)
    }
}

/// New place of a tab, as indexes in the list given to [`DocumentTabs::tabs`].
///
/// ```
/// # use ruxtui::DocumentTabMove;
/// # let change = DocumentTabMove { from: 0, to: 1 };
/// # let mut documents = vec!["main.rs", "lib.rs"];
/// let document = documents.remove(change.from);
/// documents.insert(change.to, document);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentTabMove {
    /// Where the tab is.
    pub from: usize,
    /// Where to insert it, after removing it from its old place.
    pub to: usize,
}

/// Tabs of the open documents, as in an editor or a browser, with the active document
/// under them.
///
/// It is controlled: the caller keeps the list, its order and the active tab, and
/// changes them in the callbacks. To refuse to close or to move a tab, leave the list
/// as it is. For a fixed set of panels, use [`Tabs`](super::Tabs).
///
/// Tab stops once in the row. The arrows, Home and End move through the tabs and open
/// them. Delete and Ctrl+W (Cmd+W on macOS) close the focused tab, and
/// Ctrl+Shift+Page Up and Ctrl+Shift+Page Down move it.
///
/// [`Styled`] methods adjust the container, for example `.h_full()`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, ButtonVariant, DocumentTab, DocumentTabs, IconName, tokens::ControlSize};
/// DocumentTabs::new("files", "Open files")
///     .tabs([
///         DocumentTab::new("src/main.rs", "main.rs").unsaved(true),
///         DocumentTab::new("src/lib.rs", "lib.rs"),
///     ])
///     .selected(Some(0))
///     .on_change(|index, _window, _cx| println!("open {index}"))
///     .on_close(|index, _window, _cx| println!("close {index}"))
///     .on_reorder(|change, _window, _cx| println!("{} to {}", change.from, change.to))
///     .trailing(
///         Button::icon_only("new", "New file", IconName::Plus)
///             .variant(ButtonVariant::Ghost)
///             .size(ControlSize::Sm),
///     )
///     .child("fn main() {}");
/// ```
#[derive(IntoElement)]
pub struct DocumentTabs {
    id: ElementId,
    label: SharedString,
    tabs: Vec<DocumentTab>,
    selected: Option<usize>,
    on_change: Option<IndexHandler>,
    on_close: Option<IndexHandler>,
    on_reorder: Option<ReorderHandler>,
    trailing: Option<AnyElement>,
    pub(super) docked: Option<Docked>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl DocumentTabs {
    /// Creates an empty row. Screen readers announce `label`. The `id` must be unique
    /// in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tabs: Vec::new(),
            selected: None,
            on_change: None,
            on_close: None,
            on_reorder: None,
            trailing: None,
            docked: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the open documents, from left to right. Pinned ones always come first.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = DocumentTab>) -> Self {
        self.tabs = tabs.into_iter().collect();
        self
    }

    /// Sets the index of the active tab. The row scrolls to it when it changes.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Called with the index of the tab the user opened.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with the index of the tab the user wants to close, by its button, a
    /// middle click or the keyboard. Without it, tabs have no close button.
    pub fn on_close(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Called when the user moves a tab, by dragging or with the keyboard. Pinned tabs
    /// only move among themselves. Without it, tabs stay in place.
    pub fn on_reorder(
        mut self,
        handler: impl Fn(&DocumentTabMove, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(handler));
        self
    }

    /// Shows an element after the last tab, such as a button for a new document. It
    /// stays in sight while the tabs scroll.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }
}

impl ParentElement for DocumentTabs {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for DocumentTabs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct State {
    scroll: ScrollHandle,
    /// Offset on screen. The one in `scroll` is already ahead of it after an event.
    painted: Pixels,
    /// What the row last scrolled to.
    shown: Option<Shown>,
    drag: Option<Drag>,
    last_focus: Option<LastFocus>,
}

/// The row scrolls to the active tab when one of these changes, and not on every
/// frame, so that the wheel can move away from it.
#[derive(Clone, PartialEq)]
struct Shown {
    tab: ElementId,
    position: usize,
    room: Pixels,
}

struct Drag {
    tab: ElementId,
    over_row: bool,
}

/// Outlives its tab, to notice that a tab had the focus when it closed.
struct LastFocus {
    tab: ElementId,
    position: usize,
    handle: FocusHandle,
}

/// Value of a drag. GPUI offers it to every row, so it names its own.
pub(super) struct DraggedTab {
    row: EntityId,
    pub tab: ElementId,
    title: SharedString,
    icon: Option<IconName>,
}

/// A tab as the event handlers see it. Its place in [`Behavior::tabs`] is its position
/// on screen.
struct Place {
    id: ElementId,
    /// Index in the list of the caller.
    index: usize,
    pinned: bool,
    closable: bool,
}

/// What the event handlers need. Positions count the tabs as they are on screen.
#[derive(Clone)]
struct Behavior {
    tabs: Rc<[Place]>,
    selected: Option<usize>,
    handles: Rc<[FocusHandle]>,
    state: Entity<State>,
    on_change: Option<IndexHandler>,
    on_close: Option<IndexHandler>,
    on_reorder: Option<ReorderHandler>,
    docked: Option<Docked>,
}

impl Behavior {
    fn open(&self, position: usize, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_change
            && self.selected != Some(position)
        {
            on_change(&self.tabs[position].index, window, cx);
        }
    }

    fn close(&self, position: usize, window: &mut Window, cx: &mut App) {
        let tab = &self.tabs[position];
        if let Some(on_close) = &self.on_close
            && tab.closable
        {
            on_close(&tab.index, window, cx);
        }
    }

    fn reorder(&self, from: usize, to: usize, window: &mut Window, cx: &mut App) {
        if let Some(on_reorder) = &self.on_reorder
            && from != to
        {
            // Taking the index of the tab that is there now is also right when pinned
            // tabs are spread over the list of the caller.
            let change = DocumentTabMove {
                from: self.tabs[from].index,
                to: self.tabs[to].index,
            };
            on_reorder(&change, window, cx);
        }
    }

    fn focused(&self, window: &Window) -> Option<usize> {
        self.handles
            .iter()
            .position(|handle| handle.is_focused(window))
    }

    fn position(&self, tab: &ElementId) -> Option<usize> {
        self.tabs.iter().position(|place| place.id == *tab)
    }

    /// Positions that a tab can take.
    fn group(&self, position: usize) -> Range<usize> {
        let pinned = self.tabs.iter().filter(|tab| tab.pinned).count();
        if self.tabs[position].pinned {
            0..pinned
        } else {
            pinned..self.tabs.len()
        }
    }

    /// Position that a tab gets when it is dropped at `x`.
    fn landing(&self, from: usize, x: Pixels, cx: &App) -> usize {
        let scroll = &self.state.read(cx).scroll;
        let offset = scroll.offset().x;
        let group = self.group(from);
        let before = group
            .clone()
            .filter(|position| *position != from)
            .filter_map(|position| scroll.bounds_for_item(position))
            .filter(|bounds| bounds.center().x + offset < x)
            .count();
        group.start + before
    }

    /// Position of the dragged tab, and the one it would get now.
    fn drop_target(&self, window: &Window, cx: &App) -> Option<(usize, usize)> {
        let drag = self.state.read(cx).drag.as_ref()?;
        let from = self.position(&drag.tab)?;
        let to = if drag.over_row {
            self.landing(from, window.mouse_position().x, cx)
        } else {
            from
        };
        Some((from, to))
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if keystroke.key == "escape" && self.state.read(cx).drag.is_some() {
            cx.stop_active_drag(window);
            return cx.stop_propagation();
        }
        let push = self.docked.as_ref().zip(side(&keystroke.key));
        if modifiers.alt
            && modifiers.shift
            && modifiers.number_of_modifiers() == 2
            && let Some((docked, side)) = push
            && let Some(position) = self.focused(window)
        {
            (docked.push)(self.tabs[position].index, side, window, cx);
            return cx.stop_propagation();
        }
        if let Some(position) = focus::rove(&self.handles, event, window, cx) {
            return self.open(position, window, cx);
        }
        let Some(position) = self.focused(window) else {
            return;
        };
        let only_secondary = modifiers.secondary(cx) && modifiers.number_of_modifiers() == 1;
        let only_control_shift =
            modifiers.control && modifiers.shift && modifiers.number_of_modifiers() == 2;
        match keystroke.key.as_str() {
            "delete" if self.on_close.is_some() && !modifiers.modified() => {
                self.close(position, window, cx);
            }
            // Also taken from a pinned tab, so that the application does not close
            // something else instead.
            "w" if self.on_close.is_some() && only_secondary => self.close(position, window, cx),
            key @ ("pageup" | "pagedown") if self.on_reorder.is_some() && only_control_shift => {
                let group = self.group(position);
                let to = if key == "pageup" {
                    position.saturating_sub(1).max(group.start)
                } else {
                    (position + 1).min(group.end - 1)
                };
                self.reorder(position, to, window, cx);
                focus::reveal(window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Keeps the wheel from also scrolling an area around the row, until the row gets
    /// to the end.
    fn after_wheel(&self, cx: &mut App) {
        let state = self.state.read(cx);
        if clamp(state.scroll.offset().x, &state.scroll) != state.painted {
            cx.stop_propagation();
        }
    }

    /// Moves focus to another tab when the one that had it is no longer in the list.
    fn keep_focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(position) = self.focused(window) {
            let last = LastFocus {
                tab: self.tabs[position].id.clone(),
                position,
                handle: self.handles[position].clone(),
            };
            return self
                .state
                .update(cx, |state, _| state.last_focus = Some(last));
        }
        let next = self.state.read(cx).last_focus.as_ref().and_then(|last| {
            let closed = last.handle.is_focused(window) && self.position(&last.tab).is_none();
            let neighbor = last.position.min(self.tabs.len().saturating_sub(1));
            closed.then(|| self.selected.unwrap_or(neighbor))
        });
        if let Some(handle) = next.and_then(|position| self.handles.get(position)) {
            let handle = handle.clone();
            // It can only take focus once it is in the tree.
            window.defer(cx, move |window, cx| {
                window.focus(&handle, cx);
                focus::reveal(window, cx);
            });
        }
    }

    /// Scrolls to what has to be in sight, after the tabs have their place in the frame.
    fn settle(&self, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        let scroll = state.scroll.clone();
        let (view, current) = (scroll.bounds(), scroll.offset().x);
        let dragging = state.drag.as_ref().is_some_and(|drag| drag.over_row);
        let mut next = current;

        let shown = self.selected.map(|position| Shown {
            tab: self.tabs[position].id.clone(),
            position,
            room: view.size.width,
        });
        if shown != state.shown
            && let Some(position) = self.selected
            && let Some(mut target) = scroll.bounds_for_item(position)
        {
            target.origin.x += next;
            next += shift_into_view(target, view, Axis::Horizontal);
        }

        // A request from outside belongs to an area around the row.
        let has_focus = self.handles.iter().any(|handle| handle.is_focused(window));
        if has_focus && let Some(mut target) = window.take_autoscroll() {
            target.origin.x += next - current;
            let shift = shift_into_view(target, view, Axis::Horizontal);
            next += shift;
            target.origin.x += shift;
            window.request_autoscroll(target.intersect(&view));
        }

        if dragging {
            let x = window.mouse_position().x;
            if x < view.left() + px(DRAG_SCROLL_EDGE) {
                next += px(DRAG_SCROLL_STEP);
            } else if x > view.right() - px(DRAG_SCROLL_EDGE) {
                next -= px(DRAG_SCROLL_STEP);
            }
        }

        let next = clamp(next, &scroll);
        self.state.update(cx, |state, _| {
            state.painted = current;
            state.shown = shown;
        });
        if next != current {
            let mut offset = scroll.offset();
            offset.x = next;
            scroll.set_offset(offset);
            // The tabs already have their place in this frame.
            window.defer(cx, |window, _| window.refresh());
        }
    }
}

fn side(key: &str) -> Option<DockSide> {
    Some(match key {
        "left" => DockSide::Left,
        "right" => DockSide::Right,
        "up" => DockSide::Top,
        "down" => DockSide::Bottom,
        _ => return None,
    })
}

fn clamp(offset: Pixels, scroll: &ScrollHandle) -> Pixels {
    offset.clamp(-scroll.max_offset().x, Pixels::ZERO)
}

/// Line that shows where a dragged tab lands.
fn drop_line(cx: &App) -> Div {
    div()
        .debug_selector(|| "ruxtui-document-tab-drop".into())
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(DROP_LINE))
        .rounded_full()
        .bg(cx.theme().colors.primary)
}

/// End of a tab: the pin or the dot, and the close button.
fn status(
    tab: &DocumentTab,
    position: usize,
    is_open: bool,
    behavior: &Behavior,
    cx: &App,
) -> impl IntoElement {
    let closable = behavior.on_close.is_some() && behavior.tabs[position].closable;
    let foreground = cx.theme().colors.foreground;
    let close = behavior.clone();
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rems(1.25))
        .when(tab.pinned && !tab.unsaved, |this| {
            this.child(Icon::new(IconName::Pin).size(rems(0.75)))
        })
        .when(tab.unsaved, |this| {
            this.child(
                div()
                    .debug_selector(move || format!("ruxtui-document-tab-unsaved-{position}"))
                    .size(px(DOT))
                    .rounded_full()
                    .bg(foreground.opacity(0.7))
                    .when(closable, |this| {
                        this.group_hover(GROUP, |style| style.invisible())
                    }),
            )
        })
        .when(closable, |this| {
            this.child(
                // Without a role: a tab cannot hold a button for screen readers, which
                // announce the Delete key instead.
                div()
                    .id("close")
                    .debug_selector(move || format!("ruxtui-document-tab-close-{position}"))
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(cx.theme().radius * 0.5)
                    .hover(|style| style.bg(foreground.opacity(0.1)))
                    .active(|style| style.bg(foreground.opacity(0.2)))
                    .when(!is_open || tab.unsaved, |this| {
                        this.invisible().group_hover(GROUP, |style| style.visible())
                    })
                    // Keeps the press from opening, focusing or dragging the tab.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        close.close(position, window, cx);
                    })
                    .child(Icon::new(IconName::X).size(rems(0.875))),
            )
        })
}

fn shortcuts(behavior: &Behavior, closable: bool) -> Option<String> {
    let close = (behavior.on_close.is_some() && closable).then_some("Delete");
    let reorder = behavior
        .on_reorder
        .is_some()
        .then_some("Control+Shift+PageUp Control+Shift+PageDown");
    let push = behavior
        .docked
        .as_ref()
        .map(|_| "Alt+Shift+ArrowLeft Alt+Shift+ArrowRight Alt+Shift+ArrowUp Alt+Shift+ArrowDown");
    let keys: Vec<_> = close.into_iter().chain(reorder).chain(push).collect();
    (!keys.is_empty()).then(|| keys.join(" "))
}

fn tab_element(
    tab: DocumentTab,
    position: usize,
    behavior: &Behavior,
    drop_target: Option<(usize, usize)>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let is_open = behavior.selected == Some(position);
    let handle = &behavior.handles[position];
    let focus_visible = focus::is_visible(handle, window);
    let is_dragged = drop_target.is_some_and(|(from, _)| from == position);
    let lands_here = drop_target.filter(|(from, to)| from != to && *to == position);
    let open = behavior.clone();
    let close = behavior.clone();

    div()
        .id(tab.id.clone())
        .role(Role::Tab)
        .aria_label(tab.announcement())
        .aria_selected(is_open)
        .aria_position_in_set(position + 1)
        .aria_size_of_set(behavior.tabs.len())
        .when_some(
            shortcuts(behavior, behavior.tabs[position].closable),
            |this, keys| this.aria_keyshortcuts(keys),
        )
        .debug_selector(move || format!("ruxtui-document-tab-{position}"))
        .group(GROUP)
        .map(|this| focus::track(this, handle, cx))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(rems(0.375))
        .h_full()
        .max_w(rems(MAX_WIDTH))
        .pl(space::SM)
        .pr(space::XS)
        .map(|this| tabs::surface(this, is_open, focus_visible, theme))
        .when(is_dragged, |this| this.opacity(0.5))
        .on_click(move |_, window, cx| open.open(position, window, cx))
        .on_aux_click(move |event, window, cx| {
            if event.is_middle_click() {
                close.close(position, window, cx);
            }
        })
        .when(behavior.on_reorder.is_some(), |this| {
            let dragged = DraggedTab {
                row: behavior.state.entity_id(),
                tab: tab.id.clone(),
                title: tab.title.clone(),
                icon: tab.icon,
            };
            this.on_drag(dragged, |dragged, _, _, cx| {
                cx.new(|_| DragPreview {
                    title: dragged.title.clone(),
                    icon: dragged.icon,
                })
            })
        })
        .children(tab.icon.map(Icon::new))
        .child(div().min_w_0().truncate().child(tab.title.clone()))
        .map(|this| {
            // Nothing goes at the end of a tab that a dock keeps open.
            if tab.permanent && !tab.pinned && !tab.unsaved {
                this.pr(space::SM)
            } else {
                this.child(status(&tab, position, is_open, behavior, cx))
            }
        })
        .when_some(lands_here, |this, (from, to)| {
            let line = drop_line(cx);
            // Over the border, so that it touches the end of the row.
            this.child(if to < from {
                line.left(px(-1.))
            } else {
                line.right(px(-1.))
            })
        })
        .when(focus_visible, |this| {
            let ring = focus::inner_ring(theme.colors.ring);
            this.child(ring.rounded(tabs::tab_radius(theme)))
        })
}

impl RenderOnce for DocumentTabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut tabs: Vec<_> = self.tabs.into_iter().enumerate().collect();
        tabs.sort_by_key(|(_, tab)| !tab.pinned);
        let selected = tabs
            .iter()
            .position(|(index, _)| Some(*index) == self.selected);
        let open_title = selected.map(|position| tabs[position].1.title.clone());
        let handles = focus::roving(
            tabs.iter()
                .map(|(_, tab)| (self.id.clone(), tab.id.to_string()).into()),
            selected.unwrap_or(0),
            window,
            cx,
        );
        let state = window.use_keyed_state((self.id.clone(), "row"), cx, |_, _| State::default());
        let behavior = Behavior {
            tabs: tabs
                .iter()
                .map(|(index, tab)| Place {
                    id: tab.id.clone(),
                    index: *index,
                    pinned: tab.pinned,
                    closable: !tab.pinned && !tab.permanent,
                })
                .collect(),
            selected,
            handles: handles.into(),
            state: state.clone(),
            on_change: self.on_change,
            on_close: self.on_close,
            on_reorder: self.on_reorder,
            docked: self.docked,
        };
        behavior.keep_focus(window, cx);
        if behavior
            .docked
            .as_ref()
            .is_some_and(|docked| docked.take_focus)
            && let Some(handle) = selected.and_then(|position| behavior.handles.get(position))
        {
            let handle = handle.clone();
            window.defer(cx, move |window, cx| {
                window.focus(&handle, cx);
                focus::reveal(window, cx);
            });
        }
        if !cx.has_active_drag() {
            state.update(cx, |state, _| state.drag = None);
        }
        let drop_target = behavior.drop_target(window, cx);
        let scroll = state.read(cx).scroll.clone();

        let tabs: Vec<_> = tabs
            .into_iter()
            .enumerate()
            .map(|(position, (_, tab))| {
                tab_element(tab, position, &behavior, drop_target, window, cx)
            })
            .collect();
        let (keys, wheel, settle) = (behavior.clone(), behavior.clone(), behavior.clone());
        let list = div()
            .id("list")
            .role(Role::TabList)
            .aria_label(self.label)
            .debug_selector(|| "ruxtui-document-tabs-list".into())
            .flex()
            .min_w_0()
            .h_full()
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
            .children(tabs);

        let theme = cx.theme();
        let row_id = state.entity_id();
        let row = div()
            .id("row")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::XS)
            .w_full()
            .h(ControlSize::Lg.height())
            .p(px(tabs::LIST_PADDING))
            .rounded(theme.radius)
            .bg(theme.colors.muted)
            .font_weight(weight::MEDIUM)
            // Runs after the list has moved, because it is behind it.
            .on_scroll(move |_, _, cx| wheel.after_wheel(cx))
            .on_drag_move::<DraggedTab>(move |event, _, cx| {
                let dragged = event.drag(cx);
                if dragged.row != row_id {
                    return;
                }
                let drag = Drag {
                    tab: dragged.tab.clone(),
                    over_row: event.bounds.contains(&event.event.position),
                };
                state.update(cx, |state, _| state.drag = Some(drag));
            })
            .on_drop::<DraggedTab>(move |dragged, window, cx| {
                if dragged.row != row_id {
                    if let Some(docked) = &behavior.docked {
                        (docked.adopt)(&dragged.tab, window, cx);
                    }
                } else if let Some(from) = behavior.position(&dragged.tab) {
                    let to = behavior.landing(from, window.mouse_position().x, cx);
                    behavior.reorder(from, to, window, cx);
                }
            })
            .child(list)
            .child(
                canvas(
                    move |_, window, cx| settle.settle(window, cx),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(
                self.trailing
                    .map(|trailing| div().flex_none().child(trailing)),
            );

        let mut root = div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .text_token(text::BASE);
        root.style().refine(&self.style);
        root.child(row).when(!self.children.is_empty(), |this| {
            this.child(
                div()
                    .id("panel")
                    .role(Role::TabPanel)
                    .when_some(open_title, |this, title| this.aria_label(title))
                    .flex_auto()
                    .min_h_0()
                    .children(self.children),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{
        Bounds, Modifiers, Point, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
        point,
    };

    use super::*;
    use crate::{
        Button, ScrollArea, Theme,
        components::testing::{click, draw, measure, press},
    };

    #[derive(Clone)]
    struct Document {
        name: &'static str,
        unsaved: bool,
        pinned: bool,
    }

    /// Application around the row, which does what the callbacks ask for.
    struct Desk {
        documents: Vec<Document>,
        active: Option<&'static str>,
        refuses: bool,
        log: Vec<String>,
    }

    impl Desk {
        fn names(&self) -> Vec<&'static str> {
            self.documents.iter().map(|d| d.name).collect()
        }

        fn close(&mut self, index: usize) {
            let closed = self.documents.remove(index);
            if self.active == Some(closed.name) {
                let next = index.min(self.documents.len().saturating_sub(1));
                self.active = self.documents.get(next).map(|d| d.name);
            }
        }
    }

    type Shared = Rc<RefCell<Desk>>;

    /// Names that end in `*` are not saved, and those that start with `!` are pinned.
    fn desk(names: &[&'static str]) -> Shared {
        let documents: Vec<_> = names
            .iter()
            .map(|name| Document {
                name: name.trim_matches(['*', '!']),
                unsaved: name.ends_with('*'),
                pinned: name.starts_with('!'),
            })
            .collect();
        Rc::new(RefCell::new(Desk {
            active: documents.first().map(|d| d.name),
            documents,
            refuses: false,
            log: Vec::new(),
        }))
    }

    fn row(desk: &Shared) -> DocumentTabs {
        let (change, close, reorder) = (desk.clone(), desk.clone(), desk.clone());
        let desk = desk.borrow();
        DocumentTabs::new("files", "Open files")
            .tabs(desk.documents.iter().map(|document| {
                DocumentTab::new(document.name, document.name)
                    .icon(IconName::File)
                    .unsaved(document.unsaved)
                    .pinned(document.pinned)
            }))
            .selected(
                desk.documents
                    .iter()
                    .position(|d| Some(d.name) == desk.active),
            )
            .on_change(move |index, window, _| {
                let mut desk = change.borrow_mut();
                desk.active = Some(desk.documents[*index].name);
                window.refresh();
            })
            .on_close(move |index, window, _| {
                let mut desk = close.borrow_mut();
                let name = desk.documents[*index].name;
                desk.log.push(format!("close {name}"));
                if !desk.refuses {
                    desk.close(*index);
                }
                window.refresh();
            })
            .on_reorder(move |change, window, _| {
                let mut desk = reorder.borrow_mut();
                desk.log.push(format!("{} to {}", change.from, change.to));
                if !desk.refuses {
                    let document = desk.documents.remove(change.from);
                    desk.documents.insert(change.to, document);
                }
                window.refresh();
            })
            .trailing(Button::new("new", "New").size(ControlSize::Sm))
    }

    fn open<'a>(
        cx: &'a mut TestAppContext,
        width: f32,
        names: &[&'static str],
    ) -> (Shared, &'a mut VisualTestContext) {
        let desk = desk(names);
        let state = desk.clone();
        let cx = draw(cx, move || div().w(px(width)).child(row(&state)));
        (desk, cx)
    }

    fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(selector).expect("painted")
    }

    fn hover(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_mouse_move(position, None, Modifiers::default());
    }

    fn middle_click(cx: &mut VisualTestContext, selector: &'static str) {
        let position = bounds(cx, selector).center();
        cx.simulate_mouse_down(position, MouseButton::Middle, Modifiers::default());
        cx.simulate_mouse_up(position, MouseButton::Middle, Modifiers::default());
    }

    /// Presses a tab and carries it to `to`, without letting go.
    fn drag(cx: &mut VisualTestContext, selector: &'static str, to: Point<Pixels>) {
        let start = bounds(cx, selector).center();
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        for position in [start + point(px(5.), px(0.)), to] {
            cx.simulate_mouse_move(position, MouseButton::Left, Modifiers::default());
        }
    }

    fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    }

    fn wheel(cx: &mut VisualTestContext, distance: f32) {
        let position = bounds(cx, "ruxtui-document-tabs-list").center();
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(distance))),
            ..Default::default()
        });
    }

    fn in_sight(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        let list = bounds(cx, "ruxtui-document-tabs-list");
        let tab = bounds(cx, selector);
        tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5)
    }

    fn tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .unwrap()
    }

    const MANY: [&str; 8] = [
        "one.rs", "two.rs", "three.rs", "four.rs", "five.rs", "six.rs", "seven.rs", "eight.rs",
    ];

    #[gpui::test]
    fn a_click_opens_a_tab(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c"]);
        assert_eq!(measure(cx), (600., 36.));
        click(cx, "ruxtui-document-tab-2");
        assert_eq!(desk.borrow().active, Some("c"));
        assert!(desk.borrow().log.is_empty());
    }

    #[gpui::test]
    fn arrows_open_and_wrap_around(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c"]);
        for (keys, active) in [
            ("tab right", "b"),
            ("end", "c"),
            ("right", "a"),
            ("left", "c"),
            ("home", "a"),
        ] {
            press(cx, keys);
            assert_eq!(desk.borrow().active, Some(active), "{keys}");
        }
    }

    #[gpui::test]
    fn the_button_and_the_middle_click_close(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c", "d"]);
        click(cx, "ruxtui-document-tab-close-0");
        assert_eq!(desk.borrow().names(), ["b", "c", "d"]);
        middle_click(cx, "ruxtui-document-tab-1");
        assert_eq!(desk.borrow().names(), ["b", "d"]);
        assert_eq!(desk.borrow().active, Some("b"));
        // The button of a tab in the background shows on hover.
        let close = bounds(cx, "ruxtui-document-tab-1").center();
        hover(cx, close);
        click(cx, "ruxtui-document-tab-close-1");
        assert_eq!(desk.borrow().names(), ["b"]);
        assert_eq!(desk.borrow().active, Some("b"));
    }

    #[gpui::test]
    fn the_dot_becomes_the_close_button_on_hover(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a*", "b"]);
        let dot = bounds(cx, "ruxtui-document-tab-unsaved-0");
        assert_eq!(dot.size.width, px(8.));
        assert_eq!(
            dot.center(),
            bounds(cx, "ruxtui-document-tab-close-0").center()
        );
        // Without the pointer over it, there is only the dot and no button to press.
        cx.simulate_mouse_down(dot.center(), MouseButton::Left, Modifiers::default());
        release(cx, dot.center());
        assert!(desk.borrow().log.is_empty());
        click(cx, "ruxtui-document-tab-close-0");
        assert_eq!(desk.borrow().log, ["close a"]);
    }

    #[gpui::test]
    fn keys_close_and_focus_goes_to_the_active_tab(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c", "d"]);
        press(cx, "tab right delete");
        assert_eq!(desk.borrow().names(), ["a", "c", "d"]);
        assert_eq!(desk.borrow().active, Some("c"));
        press(cx, "right");
        assert_eq!(desk.borrow().active, Some("d"));
        let close = if cfg!(target_os = "macos") {
            "cmd-w"
        } else {
            "ctrl-w"
        };
        press(cx, close);
        assert_eq!(desk.borrow().names(), ["a", "c"]);
        press(cx, "delete");
        press(cx, "delete");
        press(cx, "delete");
        assert!(desk.borrow().names().is_empty());
        assert_eq!(desk.borrow().log.len(), 4);
    }

    #[gpui::test]
    fn focus_goes_to_a_neighbor_without_an_active_tab(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c"]);
        press(cx, "tab end");
        desk.borrow_mut().active = None;
        press(cx, "delete");
        desk.borrow_mut().active = None;
        press(cx, "delete");
        assert_eq!(desk.borrow().log, ["close c", "close b"]);
    }

    #[gpui::test]
    fn the_caller_can_refuse(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b"]);
        desk.borrow_mut().refuses = true;
        press(cx, "tab delete ctrl-shift-pagedown delete");
        assert_eq!(desk.borrow().names(), ["a", "b"]);
        assert_eq!(desk.borrow().log, ["close a", "0 to 1", "close a"]);
    }

    #[gpui::test]
    fn pinned_tabs_come_first_and_do_not_close(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "!b", "c", "!d*"]);
        assert!(cx.debug_bounds("ruxtui-document-tab-close-0").is_none());
        assert!(cx.debug_bounds("ruxtui-document-tab-close-1").is_none());
        assert!(cx.debug_bounds("ruxtui-document-tab-unsaved-1").is_some());
        click(cx, "ruxtui-document-tab-0");
        assert_eq!(desk.borrow().active, Some("b"));
        middle_click(cx, "ruxtui-document-tab-0");
        press(cx, "delete ctrl-w");
        assert!(desk.borrow().log.is_empty());
        // It moves past the other pinned tab, and not out of the group.
        press(cx, "ctrl-shift-pagedown ctrl-shift-pagedown");
        assert_eq!(desk.borrow().names(), ["a", "c", "d", "b"]);
        press(cx, "right ctrl-shift-pageup");
        assert_eq!(desk.borrow().active, Some("a"));
        assert_eq!(desk.borrow().log, ["1 to 3"]);
    }

    #[gpui::test]
    fn keys_move_the_focused_tab(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c"]);
        press(cx, "tab ctrl-shift-pagedown ctrl-shift-pagedown");
        assert_eq!(desk.borrow().names(), ["b", "c", "a"]);
        press(cx, "ctrl-shift-pagedown ctrl-pageup pageup x");
        assert_eq!(desk.borrow().names(), ["b", "c", "a"]);
        press(cx, "ctrl-shift-pageup");
        assert_eq!(desk.borrow().names(), ["b", "a", "c"]);
        assert_eq!(desk.borrow().active, Some("a"));
    }

    #[gpui::test]
    fn dragging_shows_a_line_and_moves_the_tab(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b", "c", "d"]);
        let last = bounds(cx, "ruxtui-document-tab-2");
        let to = point(last.right() - px(4.), last.center().y);
        drag(cx, "ruxtui-document-tab-0", to);
        assert!(cx.debug_bounds("ruxtui-drag-preview").is_some());
        let line = bounds(cx, "ruxtui-document-tab-drop");
        assert!((line.right() - last.right()).abs() < px(1.5));
        release(cx, to);
        assert_eq!(desk.borrow().names(), ["b", "c", "a", "d"]);
        // A drag is not a click.
        assert_eq!(desk.borrow().active, Some("a"));
        assert!(cx.debug_bounds("ruxtui-document-tab-drop").is_none());

        let first = bounds(cx, "ruxtui-document-tab-0");
        let to = point(first.left() + px(2.), first.center().y);
        drag(cx, "ruxtui-document-tab-3", to);
        let line = bounds(cx, "ruxtui-document-tab-drop");
        assert!((line.left() - first.left()).abs() < px(1.5));
        release(cx, to);
        assert_eq!(desk.borrow().names(), ["d", "b", "c", "a"]);
        assert_eq!(desk.borrow().active, Some("a"));
    }

    #[gpui::test]
    fn a_drop_after_the_last_tab_moves_it_to_the_end(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["!p", "a", "b"]);
        let to = point(px(590.), px(18.));
        drag(cx, "ruxtui-document-tab-1", to);
        release(cx, to);
        assert_eq!(desk.borrow().names(), ["p", "b", "a"]);
        // A pinned tab stays before the others.
        drag(cx, "ruxtui-document-tab-0", to);
        assert!(cx.debug_bounds("ruxtui-document-tab-drop").is_none());
        release(cx, to);
        assert_eq!(desk.borrow().names(), ["p", "b", "a"]);
    }

    #[gpui::test]
    fn a_drag_can_be_cancelled(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 600., &["a", "b"]);
        let to = bounds(cx, "ruxtui-document-tab-1").center() + point(px(4.), px(0.));
        drag(cx, "ruxtui-document-tab-0", to);
        assert!(cx.debug_bounds("ruxtui-document-tab-drop").is_some());
        press(cx, "escape");
        assert!(cx.debug_bounds("ruxtui-drag-preview").is_none());
        release(cx, to);

        let below = to + point(px(0.), px(200.));
        drag(cx, "ruxtui-document-tab-0", below);
        assert!(cx.debug_bounds("ruxtui-document-tab-drop").is_none());
        release(cx, below);
        assert!(desk.borrow().log.is_empty());
    }

    #[gpui::test]
    fn a_tab_does_not_move_to_another_row(cx: &mut TestAppContext) {
        let desk = desk(&["a", "b"]);
        let state = desk.clone();
        let cx = draw(cx, move || {
            let other = DocumentTabs::new("other", "Other files")
                .tabs([DocumentTab::new("x", "x")])
                .on_reorder(|_, _, _| panic!("moved"));
            div().w(px(400.)).child(row(&state)).child(other)
        });
        let to = point(px(300.), px(54.));
        drag(cx, "ruxtui-document-tab-1", to);
        release(cx, to);
        assert!(desk.borrow().log.is_empty());
    }

    #[gpui::test]
    fn the_active_tab_stays_in_sight(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 300., &MANY);
        assert!(!in_sight(cx, "ruxtui-document-tab-7"));
        press(cx, "tab end");
        assert!(in_sight(cx, "ruxtui-document-tab-7"));
        press(cx, "home");
        assert!(in_sight(cx, "ruxtui-document-tab-0"));
        // Also when the application opens it.
        desk.borrow_mut().active = Some("six.rs");
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(in_sight(cx, "ruxtui-document-tab-5"));
        // The element at the end does not scroll.
        let list = bounds(cx, "ruxtui-document-tabs-list");
        assert!(list.right() < px(300.));
    }

    #[gpui::test]
    fn the_wheel_scrolls_and_tab_brings_the_focus_back(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, 300., &MANY);
        wheel(cx, -200.);
        cx.run_until_parked();
        assert!(!in_sight(cx, "ruxtui-document-tab-0"));
        press(cx, "tab");
        assert!(in_sight(cx, "ruxtui-document-tab-0"));
    }

    #[gpui::test]
    fn the_wheel_moves_an_area_around_only_at_the_end(cx: &mut TestAppContext) {
        let desk = desk(&MANY);
        let cx = draw(cx, move || {
            ScrollArea::new("page", "Page")
                .size(px(300.))
                .child(row(&desk))
                .child(div().h(px(900.)))
        });
        let top = bounds(cx, "ruxtui-document-tabs-list").top();
        wheel(cx, -100.);
        cx.run_until_parked();
        assert_eq!(bounds(cx, "ruxtui-document-tabs-list").top(), top);
        wheel(cx, -5000.);
        cx.run_until_parked();
        assert!(in_sight(cx, "ruxtui-document-tab-7"));
        assert_eq!(bounds(cx, "ruxtui-document-tabs-list").top(), top);
        wheel(cx, -20.);
        cx.run_until_parked();
        assert_eq!(bounds(cx, "ruxtui-document-tabs-list").top(), top - px(20.));
    }

    #[gpui::test]
    fn dragging_to_an_end_scrolls(cx: &mut TestAppContext) {
        let (desk, cx) = open(cx, 300., &MANY);
        let list = bounds(cx, "ruxtui-document-tabs-list");
        let right = point(list.right() - px(2.), list.center().y);
        drag(cx, "ruxtui-document-tab-0", right);
        for _ in 0..200 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        assert!(in_sight(cx, "ruxtui-document-tab-7"));
        release(cx, right);
        assert_eq!(desk.borrow().names().last(), Some(&"one.rs"));

        let left = point(list.left() + px(2.), list.center().y);
        drag(cx, "ruxtui-document-tab-7", left);
        for _ in 0..200 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        release(cx, left);
        assert_eq!(desk.borrow().names(), MANY);
    }

    #[gpui::test]
    fn a_long_title_is_cut(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .w(px(600.))
                .child(DocumentTabs::new("files", "Open files").tabs([
                    DocumentTab::new(1, "a very long title that does not fit in a single tab"),
                    DocumentTab::new(2, "b"),
                ]))
        });
        assert_eq!(bounds(cx, "ruxtui-document-tab-0").size.width, px(200.));
        assert!(bounds(cx, "ruxtui-document-tab-1").size.width < px(60.));
    }

    #[gpui::test]
    fn does_nothing_without_callbacks(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            DocumentTabs::new("files", "Open files")
                .tabs([DocumentTab::new("a", "a"), DocumentTab::new("b", "b")])
                .selected(Some(9))
        });
        assert!(cx.debug_bounds("ruxtui-document-tab-close-0").is_none());
        middle_click(cx, "ruxtui-document-tab-0");
        press(cx, "tab right delete ctrl-w ctrl-shift-pageup");
        let to = bounds(cx, "ruxtui-document-tab-1").center();
        drag(cx, "ruxtui-document-tab-0", to);
        assert!(cx.debug_bounds("ruxtui-drag-preview").is_none());
        release(cx, to);
    }

    #[gpui::test]
    fn the_document_fills_the_height(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(300.)).h(px(200.)).child(
                DocumentTabs::new("files", "Open files")
                    .h_full()
                    .tabs([DocumentTab::new("a", "a")])
                    .selected(Some(0))
                    .child(div().size_full().debug_selector(|| "document".into())),
            )
        });
        assert_eq!(bounds(cx, "document").size.height, px(200. - 36. - 8.));
        cx.update(|_, cx| Theme::dark().apply(cx));
        cx.run_until_parked();
        assert_eq!(bounds(cx, "document").size.width, px(300.));
    }

    #[gpui::test]
    fn screen_readers_get_the_state_of_each_tab(cx: &mut TestAppContext) {
        let desk = desk(&["a*", "!b"]);
        let cx = draw(cx, move || row(&desk).child("text"));
        let tree = tree(cx);
        for part in [
            r#""label": "Open files""#,
            r#""label": "a, unsaved changes""#,
            r#""label": "b, pinned""#,
            "Delete Control+Shift+PageUp Control+Shift+PageDown",
            r#""TabPanel""#,
        ] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
        assert!(!tree.contains("Close"));
    }
}
