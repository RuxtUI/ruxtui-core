use std::{collections::HashSet, rc::Rc, time::Duration};

use gpui::{
    AbsoluteLength, App, Div, ElementId, Entity, IntoElement, KeyDownEvent, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Stateful, StyleRefinement, Styled, Task, Window, div,
    prelude::*, px, rems,
};

use super::{
    Icon, IconName, focus, spinner,
    virtual_list::{Viewport, destination},
};
use crate::{ActiveTheme, tokens::space};

const TYPING_TIMEOUT: Duration = Duration::from_millis(1000);
/// Width in rems of one level, which is also the width of an arrow or an icon.
const LEVEL: f32 = 1.;
/// Space in rems before the first level.
const PADDING: f32 = 0.375;

type ToggleHandler = Rc<dyn Fn(&TreeToggle, &mut Window, &mut App)>;
type IdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A node of a [`Tree`], such as a file or a folder.
///
/// A node with [`children`](Self::children) is a branch, which opens and closes.
///
/// ```
/// # use ruxtui::{IconName, TreeNode};
/// TreeNode::new("src", "src")
///     .icon(IconName::Folder)
///     .open_icon(IconName::FolderOpen)
///     .children([TreeNode::new("src/main.rs", "main.rs").icon(IconName::File)]);
/// ```
///
/// To load the children only when the user opens a branch, say that it
/// [has them](Self::has_children), load them in [`Tree::on_toggle`] and pass them on
/// a later render. While an open branch has none, a spinner takes the place of its
/// arrow. If there turn out to be none, pass `has_children(false)`.
///
/// ```
/// # use ruxtui::{Tree, TreeNode};
/// let loaded: Vec<TreeNode> = Vec::new();
/// Tree::new("files", "Files")
///     .nodes([TreeNode::new("target", "target")
///         .has_children(true)
///         .children(loaded)])
///     .on_toggle(|toggle, _window, _cx| {
///         if toggle.open {
///             println!("load the children of {}", toggle.id);
///         }
///     });
/// ```
#[derive(Clone, Debug)]
pub struct TreeNode {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    open_icon: Option<IconName>,
    children: Vec<TreeNode>,
    has_children: bool,
}

impl TreeNode {
    /// Creates a node. The `id` must be unique in its tree: a path works for files.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            open_icon: None,
            children: Vec::new(),
            has_children: false,
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Icon that replaces [`icon`](Self::icon) while the node is open.
    pub fn open_icon(mut self, icon: IconName) -> Self {
        self.open_icon = Some(icon);
        self
    }

    /// Sets the nodes inside this one.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    /// Makes the node a branch even while it has no [`children`](Self::children),
    /// for children that are loaded when it opens.
    pub fn has_children(mut self, has_children: bool) -> Self {
        self.has_children = has_children;
        self
    }

    fn is_branch(&self) -> bool {
        self.has_children || !self.children.is_empty()
    }
}

/// What the user asked for with an arrow, a key or a double click on a branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeToggle {
    /// Id of the branch.
    pub id: SharedString,
    /// Whether it should be open now.
    pub open: bool,
}

/// Hierarchy of nodes that open and close, such as files in folders.
///
/// It is controlled: the caller keeps which branches are [`open`](Self::open) and
/// which node is [`selected`](Self::selected), and updates them in
/// [`on_toggle`](Self::on_toggle) and [`on_change`](Self::on_change).
///
/// It is one stop for Tab. Up, Down, Home, End, Page Up and Page Down select a node.
/// Right opens a branch and then goes to its first child. Left closes it and then
/// goes to the parent. Typing goes to the next node whose label starts with the
/// text. Enter or a double click activate a node, which also opens or closes a
/// branch. A click on the arrow only opens or closes.
///
/// The tree scrolls to the selected node when the selection changes. A node inside a
/// closed branch cannot be shown, so open its ancestors too. While it is hidden, the
/// keys start from the closest ancestor on screen.
///
/// Only the rows on screen are drawn, and they all have the same height. Give the
/// tree a height with the [`Styled`] methods, for example `.h(px(280.))` or
/// `.flex_1()`. Without one it is as tall as all its open rows.
///
/// ```
/// # use gpui::{Styled, px};
/// # use ruxtui::{Tree, TreeNode};
/// Tree::new("files", "Files")
///     .nodes([TreeNode::new("docs", "docs")
///         .children([TreeNode::new("docs/intro.md", "intro.md")])])
///     .open(["docs"])
///     .selected(Some("docs/intro.md".into()))
///     .on_toggle(|toggle, _window, _cx| println!("{toggle:?}"))
///     .on_change(|id, _window, _cx| println!("{id}"))
///     .h(px(280.));
/// ```
#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    label: SharedString,
    nodes: Rc<[TreeNode]>,
    open: HashSet<SharedString>,
    selected: Option<SharedString>,
    on_toggle: Option<ToggleHandler>,
    on_change: Option<IdHandler>,
    on_activate: Option<IdHandler>,
    style: StyleRefinement,
}

impl Tree {
    /// Creates an empty tree. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            nodes: Rc::from([]),
            open: HashSet::new(),
            selected: None,
            on_toggle: None,
            on_change: None,
            on_activate: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the nodes of the first level. For a large tree, keep an `Rc<[TreeNode]>`
    /// and pass a clone of it, so that the nodes are not rebuilt on every render.
    pub fn nodes(mut self, nodes: impl Into<Rc<[TreeNode]>>) -> Self {
        self.nodes = nodes.into();
        self
    }

    /// Sets the ids of the open branches. All others are closed.
    pub fn open<T: Into<SharedString>>(mut self, open: impl IntoIterator<Item = T>) -> Self {
        self.open = open.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the id of the selected node.
    pub fn selected(mut self, selected: Option<SharedString>) -> Self {
        self.selected = selected;
        self
    }

    /// Called when the user opens or closes a branch.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(&TreeToggle, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Called with the id of the node the user selected.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with the id of the node the user activated, with Enter or a double
    /// click.
    pub fn on_activate(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }
}

impl Styled for Tree {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A node that is on screen if scrolled to.
struct Row {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    depth: usize,
    parent: Option<usize>,
    position: usize,
    set_size: usize,
    /// Whether it is open, for a branch.
    open: Option<bool>,
    loading: bool,
}

/// Adds the nodes and everything that is open inside them.
fn flatten(
    nodes: &[TreeNode],
    open: &HashSet<SharedString>,
    depth: usize,
    parent: Option<usize>,
    rows: &mut Vec<Row>,
) {
    for (position, node) in nodes.iter().enumerate() {
        let is_open = node.is_branch().then(|| open.contains(&node.id));
        let index = rows.len();
        rows.push(Row {
            id: node.id.clone(),
            label: node.label.clone(),
            icon: match is_open {
                Some(true) => node.open_icon.or(node.icon),
                _ => node.icon,
            },
            depth,
            parent,
            position: position + 1,
            set_size: nodes.len(),
            open: is_open,
            loading: is_open == Some(true) && node.children.is_empty(),
        });
        if is_open == Some(true) {
            flatten(&node.children, open, depth + 1, Some(index), rows);
        }
    }
}

/// Fills `path` with the ids from the first level down to the node with `id`.
fn find_path<'a>(nodes: &'a [TreeNode], id: &str, path: &mut Vec<&'a SharedString>) -> bool {
    nodes.iter().any(|node| {
        path.push(&node.id);
        let found = node.id == id || find_path(&node.children, id, path);
        if !found {
            path.pop();
        }
        found
    })
}

/// Row of the selected node, or else of its closest ancestor that has one.
fn current_row(nodes: &[TreeNode], rows: &[Row], selected: &SharedString) -> Option<usize> {
    let row_of = |id: &SharedString| rows.iter().position(|row| row.id == *id);
    row_of(selected).or_else(|| {
        let mut path = Vec::new();
        find_path(nodes, selected, &mut path);
        path.into_iter().rev().find_map(row_of)
    })
}

/// The next row that starts with what was typed. The same letter again goes to the
/// next one, and a longer text can stay on the current one.
fn starting_with(rows: &[Row], typed: &str, current: Option<usize>) -> Option<usize> {
    let typed = typed.to_lowercase();
    let mut letters = typed.chars();
    let first = letters.next()?;
    let repeated = letters.all(|letter| letter == first);
    let prefix = if repeated {
        first.to_string()
    } else {
        typed.clone()
    };
    let matches = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.label.to_lowercase().starts_with(&prefix))
        .map(|(index, _)| index);
    matches
        .clone()
        .find(|index| Some(*index) > current || (!repeated && Some(*index) == current))
        .or_else(|| matches.clone().next())
}

/// What a tree remembers between frames.
#[derive(Default)]
struct Memory {
    /// Selection that was last scrolled to.
    revealed: Option<SharedString>,
    typed: String,
    forget_typed: Option<Task<()>>,
}

/// What the rows and the event handlers need.
#[derive(Clone)]
struct Behavior {
    rows: Rc<[Row]>,
    selected: Option<SharedString>,
    current: Option<usize>,
    on_toggle: Option<ToggleHandler>,
    on_change: Option<IdHandler>,
    on_activate: Option<IdHandler>,
    viewport: Viewport,
    memory: Entity<Memory>,
}

impl Behavior {
    fn select(&self, index: usize, window: &mut Window, cx: &mut App) {
        let id = &self.rows[index].id;
        if let Some(on_change) = &self.on_change
            && self.selected.as_ref() != Some(id)
        {
            on_change(id, window, cx);
        }
    }

    fn go(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.viewport.reveal(index, window);
        self.select(index, window, cx);
    }

    fn toggle(&self, index: usize, window: &mut Window, cx: &mut App) {
        let row = &self.rows[index];
        if let Some(on_toggle) = &self.on_toggle
            && let Some(open) = row.open
        {
            let toggle = TreeToggle {
                id: row.id.clone(),
                open: !open,
            };
            on_toggle(&toggle, window, cx);
        }
    }

    fn activate(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.select(index, window, cx);
        self.toggle(index, window, cx);
        if let Some(on_activate) = &self.on_activate {
            on_activate(&self.rows[index].id, window, cx);
        }
    }

    /// Adds to the text that was typed and goes to the node that starts with it.
    fn type_letters(&self, letters: &str, window: &mut Window, cx: &mut App) -> bool {
        let typed = format!("{}{letters}", self.memory.read(cx).typed);
        let Some(index) = starting_with(&self.rows, &typed, self.current) else {
            return false;
        };
        let memory = self.memory.clone();
        let forget = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(TYPING_TIMEOUT).await;
            // Only fails if the window has just been closed.
            let _ = cx.update(|_, cx| memory.update(cx, |memory, _| memory.typed.clear()));
        });
        self.memory.update(cx, |memory, _| {
            memory.typed = typed;
            memory.forget_typed = Some(forget);
        });
        self.go(index, window, cx);
        true
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return;
        }
        let key = keystroke.key.as_str();
        let row = self.current.map(|index| (index, &self.rows[index]));
        match key {
            "up" | "down" | "home" | "end" | "pageup" | "pagedown" if !modifiers.shift => {
                let page = self.viewport.page(self.rows.len());
                let Some(index) = destination(key, self.current, self.rows.len(), page) else {
                    return;
                };
                self.go(index, window, cx);
            }
            "right" | "left" if !modifiers.shift => {
                let can_toggle = self.on_toggle.is_some();
                match row {
                    None if self.rows.is_empty() => return,
                    None => self.go(0, window, cx),
                    Some((index, row)) if key == "right" => match row.open {
                        Some(false) => self.toggle(index, window, cx),
                        Some(true)
                            if self
                                .rows
                                .get(index + 1)
                                .is_some_and(|next| next.depth > row.depth) =>
                        {
                            self.go(index + 1, window, cx);
                        }
                        _ => {}
                    },
                    Some((index, row)) => {
                        if row.open == Some(true) && can_toggle {
                            self.toggle(index, window, cx);
                        } else if let Some(parent) = row.parent {
                            self.go(parent, window, cx);
                        }
                    }
                }
            }
            "enter" if !modifiers.shift => {
                let Some((index, _)) = row else {
                    return;
                };
                if !event.is_held {
                    self.activate(index, window, cx);
                }
            }
            _ => {
                let letters = match key {
                    // A space only counts in the middle of a name.
                    "space" if !self.memory.read(cx).typed.is_empty() => " ",
                    "space" => return,
                    _ => keystroke.key_char.as_deref().unwrap_or(key),
                };
                if letters.chars().count() != 1 || !self.type_letters(letters, window, cx) {
                    return;
                }
            }
        }
        cx.stop_propagation();
    }
}

fn indent(depth: usize) -> f32 {
    PADDING + depth as f32 * LEVEL
}

fn arrow(index: usize, open: bool, loading: bool, behavior: &Behavior, cx: &App) -> Stateful<Div> {
    let color = cx.theme().colors.muted_foreground;
    let id = behavior.rows[index].id.clone();
    let click = behavior.clone();
    // Larger than the drawing, to be easy to hit: 24px by the height of the row.
    div()
        .id("arrow")
        .debug_selector(move || format!("ruxtui-tree-arrow-{id}"))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(rems(1.5))
        .h(rems(1.75))
        .mx(-space::XS)
        .my(-space::XS)
        .map(|this| {
            if loading {
                this.child(spinner::indicator(rems(LEVEL), color))
            } else {
                let icon = if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                };
                this.child(Icon::new(icon).color(color))
            }
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            click.toggle(index, window, cx);
        })
}

fn render_row(index: usize, behavior: &Behavior, focused: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let row = &behavior.rows[index];
    let selected = behavior.selected.as_ref() == Some(&row.id);
    let current = behavior.current == Some(index);
    let (muted, guide) = (theme.colors.muted, theme.colors.border);
    let hover = muted.opacity(0.5);
    let id = row.id.clone();
    let click = behavior.clone();
    div()
        .id(ElementId::Name(row.id.clone()))
        .role(Role::TreeItem)
        .aria_label(row.label.clone())
        .aria_level(row.depth + 1)
        .aria_position_in_set(row.position)
        .aria_size_of_set(row.set_size)
        .aria_selected(selected)
        .when_some(row.open, |this, open| this.aria_expanded(open))
        .when(current, |this| this.aria_active_descendant())
        .debug_selector(move || format!("ruxtui-tree-{id}"))
        .relative()
        .flex()
        .items_center()
        .gap(px(6.))
        .w_full()
        .py(space::XS)
        .pl(rems(indent(row.depth)))
        .pr(rems(PADDING))
        .rounded(theme.radius_sm())
        .cursor_pointer()
        .map(|this| {
            if selected {
                this.bg(muted)
            } else if current && focused {
                this.bg(hover)
            } else {
                this.hover(move |style| style.bg(hover))
            }
        })
        .on_click(move |event, window, cx| {
            if event.click_count() == 2 {
                click.activate(index, window, cx);
            } else {
                click.select(index, window, cx);
            }
        })
        // A line under the arrow of each ancestor. Rows touch, so the lines join.
        .children((0..row.depth).map(|level| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(rems(indent(level) + LEVEL / 2.))
                .w(px(1.))
                .bg(guide)
        }))
        .child(match row.open {
            Some(open) => arrow(index, open, row.loading, behavior, cx).into_any_element(),
            None => div().flex_none().w(rems(LEVEL)).into_any_element(),
        })
        .when_some(row.icon, |this, icon| {
            this.child(Icon::new(icon).color(theme.colors.muted_foreground))
        })
        .child(div().flex_1().min_w_0().truncate().child(row.label.clone()))
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut rows = Vec::new();
        flatten(&self.nodes, &self.open, 0, None, &mut rows);
        let count = rows.len();
        let current = self
            .selected
            .as_ref()
            .and_then(|id| current_row(&self.nodes, &rows, id));

        let viewport = Viewport::new(&self.id, None, window, cx);
        let memory =
            window.use_keyed_state((self.id.clone(), "memory"), cx, |_, _| Memory::default());
        // A selection that is hidden is shown once its ancestors open.
        let shown = current.filter(|index| Some(&rows[*index].id) == self.selected.as_ref());
        if self.selected.is_none() {
            memory.update(cx, |memory, _| memory.revealed = None);
        } else if let Some(index) = shown
            && memory.read(cx).revealed != self.selected
        {
            memory.update(cx, |memory, _| memory.revealed = self.selected.clone());
            viewport.reveal(index, window);
        }

        let behavior = Behavior {
            rows: rows.into(),
            selected: self.selected,
            current,
            on_toggle: self.on_toggle,
            on_change: self.on_change,
            on_activate: self.on_activate,
            viewport: viewport.clone(),
            memory,
        };
        let focus = focus::handle(&self.id, window, cx).tab_stop(count > 0);
        let focus_visible = count > 0 && focus::is_visible(&focus, window);
        let ring = cx.theme().colors.ring.opacity(0.5);
        let radius = self
            .style
            .corner_radii
            .top_left
            .map_or(Pixels::ZERO, |radius: AbsoluteLength| {
                radius.to_pixels(window.rem_size())
            });

        let mut tree = div().id(self.id).role(Role::Tree).aria_label(self.label);
        tree.style().refine(&self.style);
        let keys = behavior.clone();
        let build = move |index, _: &mut Window, cx: &mut App| {
            render_row(index, &behavior, focus_visible, cx).into_any_element()
        };
        viewport
            .fill(tree, count, build, &focus)
            .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
            // After the scrollbar, which would take its own request to be shown.
            .map(|this| focus::track(this, &focus, cx))
            .when(focus_visible, |this| this.child(focus::ring(ring, radius)))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeSet,
    };

    use gpui::{
        MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext, point,
    };

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press, size_of, wait},
    };

    #[derive(Clone, Default)]
    struct Probe {
        nodes: Rc<RefCell<Vec<TreeNode>>>,
        open: Rc<RefCell<BTreeSet<SharedString>>>,
        selected: Rc<RefCell<Option<SharedString>>>,
        changes: Rc<RefCell<Vec<SharedString>>>,
        toggles: Rc<RefCell<Vec<TreeToggle>>>,
        activated: Rc<RefCell<Vec<SharedString>>>,
        /// Leaves out every callback.
        inert: Rc<Cell<bool>>,
    }

    fn leaf(id: &'static str) -> TreeNode {
        TreeNode::new(id, id.rsplit('/').next().unwrap())
    }

    /// `docs` (`docs/api` (`docs/api/index`), `docs/intro`), `src` (`src/lib`,
    /// `src/main`), `lazy`, `my notes`, `readme`.
    fn files() -> Vec<TreeNode> {
        vec![
            leaf("docs").icon(IconName::Folder).children([
                leaf("docs/api").children([leaf("docs/api/index")]),
                leaf("docs/intro"),
            ]),
            leaf("src")
                .icon(IconName::Folder)
                .open_icon(IconName::FolderOpen)
                .children([leaf("src/lib"), leaf("src/main")]),
            leaf("lazy").has_children(true),
            leaf("my notes"),
            leaf("readme"),
        ]
    }

    impl Probe {
        fn new(nodes: Vec<TreeNode>) -> Self {
            Self {
                nodes: Rc::new(RefCell::new(nodes)),
                ..Self::default()
            }
        }

        fn tree(&self) -> Tree {
            let tree = Tree::new("tree", "Files")
                .nodes(self.nodes.borrow().clone())
                .open(self.open.borrow().iter().cloned())
                .selected(self.selected.borrow().clone())
                .w(px(240.))
                .h(px(280.));
            if self.inert.get() {
                return tree;
            }
            let (toggled, changed, activated) = (self.clone(), self.clone(), self.clone());
            tree.on_toggle(move |toggle, window, _| {
                if toggle.open {
                    toggled.open.borrow_mut().insert(toggle.id.clone());
                } else {
                    toggled.open.borrow_mut().remove(&toggle.id);
                }
                toggled.toggles.borrow_mut().push(toggle.clone());
                window.refresh();
            })
            .on_change(move |id, window, _| {
                *changed.selected.borrow_mut() = Some(id.clone());
                changed.changes.borrow_mut().push(id.clone());
                window.refresh();
            })
            .on_activate(move |id, _, _| activated.activated.borrow_mut().push(id.clone()))
        }

        fn draw<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            let probe = self.clone();
            draw(cx, move || {
                div().child(probe.tree()).child(Button::new("next", "Next"))
            })
        }

        fn selected(&self) -> String {
            self.selected.borrow().clone().unwrap_or_default().into()
        }

        fn selected_after(&self, cx: &mut VisualTestContext, keys: &'static str) -> String {
            press(cx, keys);
            self.selected()
        }

        fn open(&self) -> Vec<String> {
            let open = self.open.borrow();
            open.iter().map(|id| id.to_string()).collect()
        }

        fn set_open(&self, ids: &[&'static str]) {
            *self.open.borrow_mut() = ids.iter().map(|id| (*id).into()).collect();
        }

        fn select(&self, cx: &mut VisualTestContext, id: &'static str) {
            *self.selected.borrow_mut() = Some(id.into());
            redraw(cx);
        }
    }

    fn redraw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn painted(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        redraw(cx);
        cx.debug_bounds(selector).is_some()
    }

    fn double_click(cx: &mut VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).expect("painted").center();
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
    }

    fn accessibility_tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        redraw(cx);
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn shows_only_what_is_open(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        assert_eq!(size_of(cx, "ruxtui-tree-docs"), (240., 28.));
        assert!(!painted(cx, "ruxtui-tree-docs/intro"));
        assert!(!painted(cx, "ruxtui-tree-arrow-readme"), "a leaf");
        probe.set_open(&["docs", "docs/api"]);
        assert!(painted(cx, "ruxtui-tree-docs/api/index"));
        probe.set_open(&["docs/api"]);
        assert!(!painted(cx, "ruxtui-tree-docs/api/index"), "parent closed");
    }

    #[gpui::test]
    fn up_down_home_and_end_select(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        press(cx, "tab");
        for (key, expected) in [
            ("down", "docs"),
            ("down", "src"),
            ("up", "docs"),
            ("end", "readme"),
            ("down", "readme"),
            ("home", "docs"),
            ("pagedown", "readme"),
            ("pageup", "docs"),
        ] {
            assert_eq!(probe.selected_after(cx, key), expected, "{key}");
        }
        probe.changes.borrow_mut().clear();
        press(cx, "up home ctrl-down shift-down alt-end escape f5");
        assert!(probe.changes.borrow().is_empty());
    }

    #[gpui::test]
    fn right_opens_then_enters_and_left_closes_then_leaves(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        press(cx, "tab right");
        assert_eq!(probe.selected(), "docs", "nothing was selected");
        press(cx, "right");
        assert_eq!(probe.open(), ["docs"]);
        assert_eq!(probe.selected(), "docs");
        assert_eq!(probe.selected_after(cx, "right"), "docs/api");
        assert_eq!(probe.selected_after(cx, "right"), "docs/api");
        assert_eq!(probe.selected_after(cx, "right"), "docs/api/index");
        assert_eq!(probe.selected_after(cx, "right"), "docs/api/index", "leaf");
        assert_eq!(probe.selected_after(cx, "left"), "docs/api");
        assert_eq!(probe.selected_after(cx, "left"), "docs/api");
        assert_eq!(probe.open(), ["docs"]);
        assert_eq!(probe.selected_after(cx, "left"), "docs");
        press(cx, "left");
        assert!(probe.open().is_empty());
        assert_eq!(probe.selected_after(cx, "left"), "docs", "no parent");
        assert!(probe.activated.borrow().is_empty());
    }

    #[gpui::test]
    fn left_with_nothing_selected_goes_to_the_first_node(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        assert_eq!(probe.selected_after(cx, "tab left"), "docs");
        assert!(probe.toggles.borrow().is_empty());
    }

    #[gpui::test]
    fn enter_activates_and_toggles_a_branch(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        press(cx, "tab enter");
        assert!(probe.activated.borrow().is_empty(), "nothing selected");
        press(cx, "down enter");
        assert_eq!(probe.open(), ["docs"]);
        press(cx, "enter shift-enter");
        assert!(probe.open().is_empty());
        press(cx, "end enter");
        assert_eq!(*probe.activated.borrow(), ["docs", "docs", "readme"]);
        assert_eq!(probe.toggles.borrow().len(), 2);
    }

    #[gpui::test]
    fn a_click_selects_and_a_double_click_activates(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        click(cx, "ruxtui-tree-src");
        click(cx, "ruxtui-tree-src");
        assert_eq!(*probe.changes.borrow(), ["src"]);
        assert!(probe.toggles.borrow().is_empty(), "a click only selects");
        double_click(cx, "ruxtui-tree-src");
        assert_eq!(probe.open(), ["src"]);
        assert_eq!(*probe.activated.borrow(), ["src"]);
        redraw(cx);
        double_click(cx, "ruxtui-tree-src/main");
        assert_eq!(probe.selected(), "src/main");
        assert_eq!(*probe.activated.borrow(), ["src", "src/main"]);
        assert_eq!(probe.selected_after(cx, "down"), "lazy", "took focus");
    }

    #[gpui::test]
    fn the_arrow_only_toggles(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        assert_eq!(size_of(cx, "ruxtui-tree-arrow-docs"), (24., 28.));
        click(cx, "ruxtui-tree-arrow-docs");
        assert_eq!(probe.open(), ["docs"]);
        redraw(cx);
        click(cx, "ruxtui-tree-arrow-docs");
        assert!(probe.open().is_empty());
        assert!(probe.changes.borrow().is_empty());
        assert!(probe.activated.borrow().is_empty());
    }

    #[gpui::test]
    fn a_hidden_selection_starts_from_its_ancestor(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        probe.set_open(&["docs"]);
        *probe.selected.borrow_mut() = Some("docs/api/index".into());
        let cx = probe.draw(cx);
        let tree = accessibility_tree(cx);
        assert!(!tree.contains("\"selected\": true"), "{tree}");
        assert_eq!(probe.selected_after(cx, "tab down"), "docs/intro");
        probe.select(cx, "docs/api/index");
        press(cx, "right");
        assert!(probe.open().contains(&"docs/api".into()));
        assert_eq!(probe.selected(), "docs/api/index");
        probe.set_open(&[]);
        redraw(cx);
        assert_eq!(probe.selected_after(cx, "down"), "src");
        probe.select(cx, "gone");
        assert_eq!(probe.selected_after(cx, "down"), "docs");
    }

    #[gpui::test]
    fn a_branch_without_children_waits_for_them(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        click(cx, "ruxtui-tree-arrow-lazy");
        assert_eq!(
            probe.toggles.borrow()[0],
            TreeToggle {
                id: "lazy".into(),
                open: true,
            }
        );
        probe.select(cx, "lazy");
        assert_eq!(probe.selected_after(cx, "right"), "lazy", "loading");
        probe.nodes.borrow_mut()[2] = leaf("lazy")
            .has_children(true)
            .children([leaf("lazy/file")]);
        redraw(cx);
        assert_eq!(probe.selected_after(cx, "right"), "lazy/file");
    }

    #[gpui::test]
    fn typing_goes_to_the_next_node_that_starts_with_it(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        probe.set_open(&["src"]);
        let cx = probe.draw(cx);
        press(cx, "tab space");
        assert_eq!(probe.selected(), "", "a space does not start a search");
        assert_eq!(probe.selected_after(cx, "m"), "src/main");
        assert_eq!(probe.selected_after(cx, "y"), "my notes");
        assert_eq!(probe.selected_after(cx, "space n"), "my notes");
        wait(cx, 1100);
        assert_eq!(probe.selected_after(cx, "l"), "src/lib", "wraps around");
        assert_eq!(probe.selected_after(cx, "l"), "lazy", "the next one");
        wait(cx, 1100);
        assert_eq!(probe.selected_after(cx, "shift-r"), "readme");
        wait(cx, 1100);
        assert_eq!(probe.selected_after(cx, "z"), "readme", "no match");
    }

    fn many() -> Vec<TreeNode> {
        let children = (0..1_000).map(|n| TreeNode::new(format!("f{n}"), format!("File {n}")));
        vec![leaf("all").children(children), leaf("last")]
    }

    #[gpui::test]
    fn draws_only_the_rows_on_screen_and_follows_the_keys(cx: &mut TestAppContext) {
        let probe = Probe::new(many());
        probe.set_open(&["all"]);
        let cx = probe.draw(cx);
        assert!(painted(cx, "ruxtui-tree-f8"));
        assert!(!painted(cx, "ruxtui-tree-f500"));
        press(cx, "tab end");
        assert!(painted(cx, "ruxtui-tree-last"));
        assert!(!painted(cx, "ruxtui-tree-f8"));
        press(cx, "home pagedown");
        assert_eq!(probe.selected(), "f9", "ten rows fit");
    }

    #[gpui::test]
    fn scrolls_to_the_selection_set_by_the_caller(cx: &mut TestAppContext) {
        let probe = Probe::new(many());
        probe.set_open(&["all"]);
        *probe.selected.borrow_mut() = Some("f500".into());
        let cx = probe.draw(cx);
        assert!(painted(cx, "ruxtui-tree-f500"), "from the first frame");
        probe.select(cx, "f900");
        assert!(painted(cx, "ruxtui-tree-f900"));
        probe.set_open(&[]);
        redraw(cx);
        probe.select(cx, "f100");
        assert!(!painted(cx, "ruxtui-tree-f100"), "hidden");
        probe.set_open(&["all"]);
        redraw(cx);
        assert!(painted(cx, "ruxtui-tree-f100"), "shown once it opens");
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-5_000.))),
            ..Default::default()
        });
        assert!(!painted(cx, "ruxtui-tree-f100"), "the wheel moves away");
        *probe.selected.borrow_mut() = None;
        redraw(cx);
        probe.select(cx, "f100");
        assert!(painted(cx, "ruxtui-tree-f100"), "selected again");
    }

    #[gpui::test]
    fn without_callbacks_nothing_changes(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        probe.set_open(&["docs"]);
        *probe.selected.borrow_mut() = Some("docs".into());
        probe.inert.set(true);
        let cx = probe.draw(cx);
        press(cx, "tab down right enter d left");
        click(cx, "ruxtui-tree-arrow-docs");
        double_click(cx, "ruxtui-tree-src");
        assert!(painted(cx, "ruxtui-tree-docs/intro"));
        assert_eq!(probe.selected(), "docs");
    }

    #[gpui::test]
    fn an_empty_tree_takes_no_focus(cx: &mut TestAppContext) {
        let cx = draw(cx, || Tree::new("tree", "Files").w(px(200.)));
        press(cx, "tab down right left end enter a");
        cx.update(|window, cx| {
            window.focus_next(cx);
            assert!(window.focused(cx).is_none());
        });
    }

    #[gpui::test]
    fn the_tree_is_one_stop_for_tab(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        let cx = probe.draw(cx);
        press(cx, "tab down tab down");
        assert_eq!(*probe.changes.borrow(), ["docs"]);
        press(cx, "shift-tab down");
        assert_eq!(*probe.changes.borrow(), ["docs", "src"]);
    }

    #[gpui::test]
    fn screen_readers_get_the_hierarchy(cx: &mut TestAppContext) {
        let probe = Probe::new(files());
        probe.set_open(&["docs"]);
        *probe.selected.borrow_mut() = Some("docs/intro".into());
        let cx = probe.draw(cx);
        press(cx, "tab");
        let tree = accessibility_tree(cx);
        for expected in [
            "\"Tree\"",
            "\"TreeItem\"",
            "\"Files\"",
            "\"intro\"",
            "\"level\": 2",
            "\"size_of_set\": 5",
            "\"position_in_set\": 2",
            "\"selected\": true",
            "\"expanded\": true",
            "\"expanded\": false",
        ] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "{tree}"
        );
    }
}
