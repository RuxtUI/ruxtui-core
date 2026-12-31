use std::{rc::Rc, time::Duration};

use gpui::{
    AbsoluteLength, AnyElement, App, Bounds, Div, ElementId, Entity, FocusHandle, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, RenderOnce, Role, SharedString, Stateful, StyleRefinement, Styled, Window, canvas, div,
    point, prelude::*, px, relative, rems,
};

use super::{Icon, IconName, LiveRegion, focus, presence};
use crate::{
    ActiveTheme, Theme,
    tokens::{TextToken as _, space, text, weight},
};

const GAP: Pixels = px(16.);
const DURATION: Duration = Duration::from_millis(200);
const COLUMNS: usize = 12;
const ROW_HEIGHT: f32 = 5.;

type ChangeHandler = Rc<dyn Fn(&[GridArea], &mut Window, &mut App)>;

/// Cells that a panel of a [`GridLayout`] takes. Columns and rows count from 0.
///
/// ```
/// # use ruxtui::GridArea;
/// // The left half of a grid of 12 columns, two rows high.
/// assert_eq!(GridArea::new(0, 0, 6, 2).columns, 6);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridArea {
    /// First column.
    pub column: usize,
    /// First row.
    pub row: usize,
    /// Width, in columns.
    pub columns: usize,
    /// Height, in rows.
    pub rows: usize,
}

impl GridArea {
    /// Creates an area from its first column and row, and its size.
    pub const fn new(column: usize, row: usize, columns: usize, rows: usize) -> Self {
        Self {
            column,
            row,
            columns,
            rows,
        }
    }

    fn bottom(self) -> usize {
        self.row + self.rows
    }

    fn shares_columns(self, other: Self) -> bool {
        self.column < other.column + other.columns && other.column < self.column + self.columns
    }

    fn fit(self, columns: usize) -> Self {
        let width = self.columns.clamp(1, columns);
        Self {
            column: self.column.min(columns - width),
            columns: width,
            rows: self.rows.max(1),
            ..self
        }
    }
}

/// Panel of a [`GridLayout`]: a title, which moves it, and its content.
pub struct GridPanel {
    id: ElementId,
    title: SharedString,
    area: GridArea,
    min: (usize, usize),
    children: Vec<AnyElement>,
}

impl GridPanel {
    /// Creates a panel. The `id` must be unique in the grid and stay the same when the
    /// panel moves.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, area: GridArea) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            area,
            min: (1, 1),
            children: Vec::new(),
        }
    }

    /// Sets the smallest size that the user can give it, in columns and rows. By default
    /// it is one cell.
    pub fn min_size(mut self, columns: usize, rows: usize) -> Self {
        self.min = (columns.max(1), rows.max(1));
        self
    }
}

impl ParentElement for GridPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Panels that the user moves and resizes, as in a dashboard.
///
/// Drag a panel by its title, or its corner to resize it. With the keyboard, focus its
/// handle and press the arrows, with Shift to resize. The others make room, and panels go
/// up to fill what is empty. Escape gives up a drag.
///
/// It is controlled: the caller keeps the area of each panel and changes it in
/// [`on_change`](Self::on_change). The grid is as wide as its container and as tall as its
/// rows.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{GridArea, GridLayout, GridPanel};
/// GridLayout::new("dashboard", "Dashboard")
///     .panels([
///         GridPanel::new("sales", "Sales", GridArea::new(0, 0, 8, 3)).child("$ 12,400"),
///         GridPanel::new("orders", "Orders", GridArea::new(8, 0, 4, 3)).child("84"),
///     ])
///     .on_change(|areas, _window, _cx| println!("{areas:?}"));
/// ```
#[derive(IntoElement)]
pub struct GridLayout {
    id: ElementId,
    label: SharedString,
    columns: usize,
    row_height: AbsoluteLength,
    panels: Vec<GridPanel>,
    disabled: bool,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl GridLayout {
    /// Creates an empty grid. `label` is the name announced by screen readers. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            columns: COLUMNS,
            row_height: rems(ROW_HEIGHT).into(),
            panels: Vec::new(),
            disabled: false,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets how many columns there are. The default is 12. For a narrow window, use 1
    /// column and [`disabled`](Self::disabled): the panels go one under the other and the
    /// areas that you keep do not change.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Sets the height of a row, with the space between panels. The default is 5 rem.
    pub fn row_height(mut self, height: impl Into<AbsoluteLength>) -> Self {
        self.row_height = height.into();
        self
    }

    /// Adds panels.
    pub fn panels(mut self, panels: impl IntoIterator<Item = GridPanel>) -> Self {
        self.panels.extend(panels);
        self
    }

    /// When disabled, the panels stay where they are.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when the user moves or resizes a panel, with the new area of every panel, in
    /// the order of [`panels`](Self::panels).
    pub fn on_change(
        mut self,
        handler: impl Fn(&[GridArea], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for GridLayout {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Moves every panel up until it touches another, in the order of their rows. When
/// `moved` starts at the row of another, it goes `after` that one or before it.
fn settle(areas: &mut [GridArea], moved: Option<(usize, bool)>) {
    let mut order: Vec<_> = (0..areas.len()).collect();
    order.sort_by_key(|&index| {
        let tie = match moved {
            Some((panel, after)) if panel == index => {
                if after {
                    2
                } else {
                    0
                }
            }
            _ => 1,
        };
        (areas[index].row, tie, areas[index].column)
    });
    for (position, &index) in order.iter().enumerate() {
        areas[index].row = order[..position]
            .iter()
            .map(|&above| areas[above])
            .filter(|above| above.shares_columns(areas[index]))
            .map(GridArea::bottom)
            .max()
            .unwrap_or(0);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Move,
    Resize,
}

/// The places of the panels and the limits of a change.
struct Grid {
    columns: usize,
    areas: Vec<GridArea>,
    mins: Vec<(usize, usize)>,
}

impl Grid {
    fn new(columns: usize, panels: &[GridPanel]) -> Self {
        let mut areas: Vec<_> = panels.iter().map(|panel| panel.area.fit(columns)).collect();
        settle(&mut areas, None);
        Self {
            columns,
            areas,
            mins: panels.iter().map(|panel| panel.min).collect(),
        }
    }

    /// The areas after moving a side of the panel by this many columns and rows.
    fn change(&self, index: usize, change: Change, by: Point<f32>) -> Vec<GridArea> {
        let mut areas = self.areas.clone();
        let old = areas[index];
        let add = |value: usize, by: f32| (value as f32 + by).round().max(0.) as usize;
        let area = &mut areas[index];
        match change {
            Change::Move => {
                area.column = add(old.column, by.x).min(self.columns - old.columns);
                area.row = add(old.row, by.y);
            }
            Change::Resize => {
                let (columns, rows) = self.mins[index];
                let room = self.columns - old.column;
                area.columns = add(old.columns, by.x).clamp(columns.min(room), room);
                area.rows = add(old.rows, by.y).max(rows);
            }
        }
        let after = area.row > old.row;
        settle(&mut areas, Some((index, after)));
        areas
    }

    /// Like [`change`](Self::change) with one cell. A panel goes over a neighbor of any
    /// height at once, because half of the way changes nothing.
    fn step(&self, index: usize, change: Change, by: Point<f32>) -> Option<Vec<GridArea>> {
        let rows = self.rows().max(1);
        let steps = if change == Change::Move && by.y != 0. {
            rows
        } else {
            1
        };
        (1..=steps)
            .map(|step| self.change(index, change, by * step as f32))
            .find(|areas| *areas != self.areas)
    }

    fn rows(&self) -> usize {
        rows(&self.areas)
    }
}

fn rows(areas: &[GridArea]) -> usize {
    areas.iter().map(|area| area.bottom()).max().unwrap_or(0)
}

#[derive(Default)]
struct State {
    drag: Option<Drag>,
    /// What screen readers announce after a change with the keyboard.
    news: SharedString,
}

#[derive(Clone, Copy, PartialEq)]
struct Drag {
    index: usize,
    change: Change,
    start: Point<Pixels>,
    /// How far the pointer went, in columns and rows.
    by: Point<f32>,
}

/// Follows a drag on the whole window. It covers the grid, to know the width of a column.
fn follow_drag(
    grid: Rc<Grid>,
    state: Entity<State>,
    row: Pixels,
    on_change: ChangeHandler,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let column = bounds.size.width / grid.columns as f32;
            let dragged = state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if !phase.bubble() || dragged.read(cx).drag.is_none() {
                    return;
                }
                dragged.update(cx, |state, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        // The button was released outside the window.
                        state.drag = None;
                    } else if let Some(drag) = &mut state.drag {
                        let by = event.position - drag.start;
                        drag.by = point(by.x / column, by.y / row);
                    }
                    cx.notify();
                });
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if !phase.bubble() || event.button != MouseButton::Left {
                    return;
                }
                let Some(drag) = state.read(cx).drag else {
                    return;
                };
                state.update(cx, |state, cx| {
                    state.drag = None;
                    cx.notify();
                });
                if drag.index < grid.areas.len() {
                    let areas = grid.change(drag.index, drag.change, drag.by);
                    if areas != grid.areas {
                        on_change(&areas, window, cx);
                    }
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// What moves a panel.
struct Handles {
    index: usize,
    grid: Rc<Grid>,
    state: Entity<State>,
    on_change: Option<ChangeHandler>,
}

impl Handles {
    fn press(&self, change: Change) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let (index, state) = (self.index, self.state.clone());
        move |event, _, cx| {
            state.update(cx, |state, cx| {
                state.drag = Some(Drag {
                    index,
                    change,
                    start: event.position,
                    by: Point::default(),
                });
                cx.notify();
            });
        }
    }

    fn header(
        &self,
        title: &SharedString,
        focus: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let index = self.index;
        let theme = cx.theme();
        let header = div()
            .id("header")
            .debug_selector(move || format!("ruxtui-grid-layout-header-{index}"))
            .flex()
            .flex_none()
            .items_center()
            .gap(space::SM)
            .font_weight(weight::MEDIUM);
        let title_text = div().min_w_0().truncate().child(title.clone());
        let Some(on_change) = self.on_change.clone() else {
            return header.child(title_text);
        };
        let focused = focus.clone();
        header
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, self.press(Change::Move))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focused, cx);
                window.prevent_default();
            })
            .child(self.grip(title, focus, on_change, window, theme, cx))
            .child(title_text)
    }

    /// The part that takes the keyboard.
    fn grip(
        &self,
        title: &SharedString,
        focus: &FocusHandle,
        on_change: ChangeHandler,
        window: &Window,
        theme: &Theme,
        cx: &App,
    ) -> impl IntoElement {
        let (index, grid, state) = (self.index, self.grid.clone(), self.state.clone());
        let (colors, radius) = (&theme.colors, theme.radius_sm());
        let name = title.clone();
        let grip = div()
            .id("grip")
            .role(Role::Button)
            .aria_label(title.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(1.5))
            .rounded(radius)
            .text_color(colors.muted_foreground);
        focus::track(grip, focus, cx)
            .when(focus::is_visible(focus, window), |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), radius))
            })
            .child(Icon::new(IconName::GripVertical))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let keystroke = &event.keystroke;
                let by = match keystroke.key.as_str() {
                    "left" => point(-1., 0.),
                    "right" => point(1., 0.),
                    "up" => point(0., -1.),
                    "down" => point(0., 1.),
                    _ => return,
                };
                let change = match keystroke.modifiers.number_of_modifiers() {
                    0 => Change::Move,
                    1 if keystroke.modifiers.shift => Change::Resize,
                    _ => return,
                };
                cx.stop_propagation();
                let Some(areas) = grid.step(index, change, by) else {
                    return;
                };
                let area = areas[index];
                state.update(cx, |state, cx| {
                    state.news = format!(
                        "{name}, {} / {}, {} × {}",
                        area.column + 1,
                        area.row + 1,
                        area.columns,
                        area.rows
                    )
                    .into();
                    cx.notify();
                });
                on_change(&areas, window, cx);
                focus::reveal(window, cx);
            })
    }

    fn corner(&self, theme: &Theme) -> Option<impl IntoElement> {
        self.on_change.as_ref()?;
        let index = self.index;
        let color = theme.colors.muted_foreground;
        Some(
            div()
                .id("corner")
                .debug_selector(move || format!("ruxtui-grid-layout-corner-{index}"))
                .absolute()
                .right_0()
                .bottom_0()
                .size(space::LG)
                .cursor_nwse_resize()
                .on_mouse_down(MouseButton::Left, self.press(Change::Resize))
                .child(
                    div()
                        .absolute()
                        .right(px(5.))
                        .bottom(px(5.))
                        .size(px(6.))
                        .border_r_1()
                        .border_b_1()
                        .border_color(color),
                ),
        )
    }
}

/// A box over these cells. The padding is the space between panels.
fn place(column: f32, row: f32, area: GridArea, columns: usize, height: Pixels) -> Div {
    div()
        .absolute()
        .left(relative(column / columns as f32))
        .top(height * row)
        .w(relative(area.columns as f32 / columns as f32))
        .h(height * area.rows as f32)
        .p(GAP / 2.)
}

impl RenderOnce for GridLayout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "grid"), cx, |_, _| State::default());
        let columns = self.columns;
        let height = self.row_height.to_pixels(window.rem_size()).max(px(1.));
        let on_change = self.on_change.filter(|_| !self.disabled);
        let grid = Rc::new(Grid::new(columns, &self.panels));
        let drag = state
            .read(cx)
            .drag
            .filter(|drag| on_change.is_some() && drag.index < grid.areas.len());
        let areas = match drag {
            Some(drag) => grid.change(drag.index, drag.change, drag.by),
            None => grid.areas.clone(),
        };

        let mut panels: Vec<_> = self
            .panels
            .into_iter()
            .enumerate()
            .map(|(index, panel)| {
                let key = ElementId::from((self.id.clone(), panel.id.to_string()));
                let focus = focus::handle(&key, window, cx);
                let moving = drag.filter(|drag| drag.index == index && drag.change == Change::Move);
                let area = areas[index];
                let at = match moving {
                    // Under the pointer, not in the place where it will go.
                    Some(drag) => {
                        let old = grid.areas[index];
                        point(old.column as f32 + drag.by.x, old.row as f32 + drag.by.y)
                    }
                    None => point(area.column as f32, area.row as f32),
                };
                let jump = moving.is_some();
                let mut glide = |axis: &'static str, target: f32| {
                    let key = ElementId::from((key.clone(), axis));
                    presence::glide(DURATION, &key, target, jump, window, cx)
                };
                let (column, row) = (glide("column", at.x), glide("row", at.y));
                let handles = Handles {
                    index,
                    grid: grid.clone(),
                    state: state.clone(),
                    on_change: on_change.clone(),
                };
                let header = handles.header(&panel.title, &focus, window, cx);
                let theme = cx.theme();
                let colors = &theme.colors;
                let element = place(column, row, area, columns, height).child(
                    div()
                        .id(panel.id)
                        .debug_selector(move || format!("ruxtui-grid-layout-panel-{index}"))
                        .role(Role::Group)
                        .aria_label(panel.title)
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(space::SM)
                        .size_full()
                        .p(space::MD)
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(colors.border)
                        .bg(colors.card)
                        .text_color(colors.card_foreground)
                        .when(jump, |this| this.shadow_lg())
                        .child(header)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_h_0()
                                .overflow_hidden()
                                .children(panel.children),
                        )
                        .children(handles.corner(theme)),
                );
                (jump, element)
            })
            .collect();
        // The one that moves goes over the others.
        panels.sort_by_key(|(moving, _)| *moving);

        let theme = cx.theme();
        let landing = drag.filter(|drag| drag.change == Change::Move).map(|drag| {
            let area = areas[drag.index];
            place(area.column as f32, area.row as f32, area, columns, height).child(
                div()
                    .debug_selector(|| "ruxtui-grid-layout-landing".into())
                    .size_full()
                    .rounded(theme.radius)
                    .bg(theme.colors.muted),
            )
        });
        let news = state.read(cx).news.clone();
        let mut root = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .w_full()
            .text_token(text::BASE);
        root.style().refine(&self.style);
        root.when(drag.is_some(), |this| {
            let state = state.clone();
            this.on_key_down(move |event, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        state.drag = None;
                        cx.notify();
                    });
                }
            })
        })
        .child(
            div()
                .relative()
                .flex_none()
                // The panels at the edges touch the edges.
                .m(-GAP / 2.)
                .h(height * rows(&areas) as f32)
                .children(landing)
                .children(panels.into_iter().map(|(_, panel)| panel))
                .when_some(on_change, |this, on_change| {
                    this.child(follow_drag(grid, state, height, on_change))
                }),
        )
        .child(LiveRegion::around("news", news, div().absolute()))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{draw, press, wait};

    type Areas = Rc<RefCell<Vec<GridArea>>>;

    /// `a` and `b` share the top, and `c` is under both.
    const START: [GridArea; 3] = [
        GridArea::new(0, 0, 2, 2),
        GridArea::new(2, 0, 2, 1),
        GridArea::new(0, 2, 4, 1),
    ];

    /// Columns and rows of 100 px.
    fn open(cx: &mut TestAppContext, disabled: bool) -> (Areas, &mut VisualTestContext) {
        let areas: Areas = Rc::new(RefCell::new(START.to_vec()));
        let state = areas.clone();
        let cx = draw(cx, move || {
            let (current, state) = (state.borrow().clone(), state.clone());
            GridLayout::new("grid", "Dashboard")
                .w(px(400.) - GAP)
                .columns(4)
                .row_height(px(100.))
                .disabled(disabled)
                .panels(
                    ["a", "b", "c"]
                        .into_iter()
                        .zip(current)
                        .map(|(name, area)| GridPanel::new(name, name, area).min_size(1, 1)),
                )
                .on_change(move |areas, window, _| {
                    *state.borrow_mut() = areas.to_vec();
                    window.refresh();
                })
        });
        (areas, cx)
    }

    fn drag(cx: &mut VisualTestContext, from: &'static str, by: (f32, f32)) -> Point<Pixels> {
        let start = cx.debug_bounds(from).unwrap().center();
        let to = start + point(px(by.0), px(by.1));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        to
    }

    fn drop_at(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    }

    fn grid(columns: usize, areas: &[GridArea]) -> Grid {
        let panels: Vec<_> = areas
            .iter()
            .enumerate()
            .map(|(index, area)| GridPanel::new(index, "", *area))
            .collect();
        Grid::new(columns, &panels)
    }

    #[test]
    fn panels_fit_the_columns_and_fill_what_is_empty() {
        let tidy = grid(4, &[GridArea::new(3, 5, 9, 0), GridArea::new(3, 9, 2, 2)]);
        assert_eq!(
            tidy.areas,
            [GridArea::new(0, 0, 4, 1), GridArea::new(2, 1, 2, 2)]
        );
        let stacked = grid(1, &START);
        let rows: Vec<_> = stacked.areas.iter().map(|area| area.row).collect();
        assert_eq!(rows, [0, 2, 3]);
        assert_eq!(grid(4, &[]).rows(), 0);
    }

    #[test]
    fn no_change_makes_panels_overlap() {
        let grid = grid(4, &START);
        for index in 0..3 {
            for change in [Change::Move, Change::Resize] {
                for (x, y) in (-5..6).flat_map(|x| (-5..6).map(move |y| (x, y))) {
                    let areas = grid.change(index, change, point(x as f32, y as f32));
                    for (first, a) in areas.iter().enumerate() {
                        assert!(a.column + a.columns <= 4 && a.columns > 0 && a.rows > 0);
                        for b in &areas[first + 1..] {
                            let apart = a.bottom() <= b.row || b.bottom() <= a.row;
                            assert!(apart || !a.shares_columns(*b), "{areas:?}");
                        }
                    }
                }
            }
        }
    }

    #[gpui::test]
    fn dragging_shows_where_the_panel_lands(cx: &mut TestAppContext) {
        let (areas, cx) = open(cx, false);
        let before = cx.debug_bounds("ruxtui-grid-layout-panel-2").unwrap();
        let to = drag(cx, "ruxtui-grid-layout-header-2", (10., -190.));
        let panel = cx.debug_bounds("ruxtui-grid-layout-panel-2").unwrap();
        assert_eq!(panel.origin, before.origin + point(px(10.), px(-190.)));
        let landing = cx.debug_bounds("ruxtui-grid-layout-landing").unwrap();
        assert_eq!(landing.origin.y, before.origin.y - px(200.));
        assert_eq!(*areas.borrow(), START, "nothing changes before the drop");

        drop_at(cx, to);
        assert_eq!(
            *areas.borrow(),
            [
                GridArea::new(0, 1, 2, 2),
                GridArea::new(2, 1, 2, 1),
                GridArea::new(0, 0, 4, 1),
            ]
        );
        assert!(cx.debug_bounds("ruxtui-grid-layout-landing").is_none());
        wait(cx, 300);
        let panel = cx.debug_bounds("ruxtui-grid-layout-panel-2").unwrap();
        assert_eq!(panel.origin, landing.origin);
    }

    #[gpui::test]
    fn dragging_the_corner_resizes(cx: &mut TestAppContext) {
        let (areas, cx) = open(cx, false);
        let to = drag(cx, "ruxtui-grid-layout-corner-1", (-110., 90.));
        drop_at(cx, to);
        assert_eq!(areas.borrow()[1], GridArea::new(2, 0, 1, 2));
        let to = drag(cx, "ruxtui-grid-layout-corner-1", (-900., -900.));
        drop_at(cx, to);
        assert_eq!(areas.borrow()[1], GridArea::new(2, 0, 1, 1), "its minimum");
    }

    #[gpui::test]
    fn a_drag_can_be_given_up(cx: &mut TestAppContext) {
        let (areas, cx) = open(cx, false);
        let to = drag(cx, "ruxtui-grid-layout-header-0", (200., 0.));
        press(cx, "escape");
        assert!(cx.debug_bounds("ruxtui-grid-layout-landing").is_none());
        drop_at(cx, to);
        assert_eq!(*areas.borrow(), START);

        drag(cx, "ruxtui-grid-layout-header-0", (200., 0.));
        cx.simulate_mouse_move(to, None, Modifiers::default());
        assert!(cx.debug_bounds("ruxtui-grid-layout-landing").is_none());
        assert_eq!(*areas.borrow(), START);
    }

    #[gpui::test]
    fn the_keyboard_moves_and_resizes(cx: &mut TestAppContext) {
        let (areas, cx) = open(cx, false);
        press(cx, "tab down");
        assert_eq!(areas.borrow()[0].row, 2, "under the wide one");
        assert_eq!(areas.borrow()[2].row, 1, "under the one on the right");
        press(cx, "up");
        assert_eq!(*areas.borrow(), START);
        press(cx, "shift-left shift-down");
        assert_eq!(areas.borrow()[0], GridArea::new(0, 0, 1, 3));
        press(cx, "right left left ctrl-right x");
        assert_eq!(areas.borrow()[0], GridArea::new(0, 0, 1, 3));
    }

    #[gpui::test]
    fn does_not_move_when_disabled(cx: &mut TestAppContext) {
        let (areas, cx) = open(cx, true);
        let to = drag(cx, "ruxtui-grid-layout-header-0", (200., 0.));
        drop_at(cx, to);
        press(cx, "tab down");
        assert_eq!(*areas.borrow(), START);
        assert!(cx.debug_bounds("ruxtui-grid-layout-corner-0").is_none());
    }
}
