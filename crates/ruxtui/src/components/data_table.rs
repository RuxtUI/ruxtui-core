use std::{collections::BTreeSet, rc::Rc};

use gpui::{
    AbsoluteLength, AnyElement, App, Axis, Bounds, CursorStyle, Div, ElementId, Entity,
    FocusHandle, IntoElement, KeyDownEvent, ListHorizontalSizingBehavior, ListSizingBehavior,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, RenderOnce,
    Role, ScrollStrategy, SharedString, Stateful, StyleRefinement, Styled, Toggled,
    UniformListScrollHandle, Window, canvas, div, prelude::*, px, rems, uniform_list,
};

use super::{
    Icon, IconName, ScrollAxes, TableCell, checkbox, focus,
    scroll_area::{Scrolling, shift_into_view},
    virtual_list::destination,
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

mod edit;

pub use edit::DataTableEdit;
use edit::{EditHandler, EditText, Editing};

const DEFAULT_MIN_WIDTH: f32 = 48.;
const CHECKBOX_WIDTH: f32 = 32.;
/// Distance that Shift and an arrow move the edge of a column.
const RESIZE_STEP: f32 = 16.;
const HANDLE_WIDTH: f32 = 8.;

/// Direction in which a column of a [`DataTable`] is sorted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDirection {
    /// Smallest first.
    Ascending,
    /// Largest first.
    Descending,
}

impl SortDirection {
    fn reversed(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// Column of a [`DataTable`]. A string makes one that shares the free width.
pub struct DataTableColumn {
    title: SharedString,
    width: Option<Pixels>,
    min_width: Pixels,
    align_end: bool,
    sortable: bool,
    editable: bool,
}

impl DataTableColumn {
    /// Creates a column that shares the free width.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            width: None,
            min_width: px(DEFAULT_MIN_WIDTH),
            align_end: false,
            sortable: false,
            editable: false,
        }
    }

    /// Sets a fixed width. The columns without one share what is left.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Sets the smallest width, 48px by default. When the columns do not fit, the
    /// table scrolls sideways.
    pub fn min_width(mut self, width: impl Into<Pixels>) -> Self {
        self.min_width = width.into();
        self
    }

    /// Aligns the content to the right, for numbers.
    pub fn align_end(mut self) -> Self {
        self.align_end = true;
        self
    }

    /// Lets the user sort by this column, through [`DataTable::on_sort`].
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// Lets the user type in the cells of this column, through [`DataTable::on_edit`].
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }

    /// Width it takes at least.
    fn base_width(&self) -> Pixels {
        self.width
            .map_or(self.min_width, |width| width.max(self.min_width))
    }

    fn cell(&self) -> Div {
        cell()
            .when(self.align_end, |this| this.justify_end())
            .map(|this| match self.width {
                Some(_) => this.flex_none().w(self.base_width()),
                None => this.flex_1().min_w(self.min_width),
            })
    }
}

impl<T: Into<SharedString>> From<T> for DataTableColumn {
    fn from(title: T) -> Self {
        Self::new(title)
    }
}

fn cell() -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .h_full()
        .min_w_0()
        .px(space::SM)
        .whitespace_nowrap()
}

fn checkbox_cell() -> Div {
    cell().flex_none().w(px(CHECKBOX_WIDTH))
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

type CellBuilder = Rc<dyn Fn(usize, usize, &mut Window, &mut App) -> TableCell>;
type SortHandler = Rc<dyn Fn(&(usize, SortDirection), &mut Window, &mut App)>;
type ResizeHandler = Rc<dyn Fn(&(usize, Pixels), &mut Window, &mut App)>;
type SelectionHandler = Rc<dyn Fn(&BTreeSet<usize>, &mut Window, &mut App)>;
type ActivateHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Table for large lists that only draws the rows on screen, with sorting, row
/// selection and columns that the user resizes.
///
/// Give it a height with the [`Styled`] methods, for example `.h(px(320.))` or
/// `.flex_1()`. Without one it is as tall as all its rows, and draws all of them.
/// The header stays in place while the rows scroll, and moves sideways with them.
///
/// The caller owns the data: it keeps the order of the rows, the selection and the
/// column widths, and updates them in [`on_sort`](Self::on_sort),
/// [`on_selection_change`](Self::on_selection_change) and
/// [`on_resize`](Self::on_resize). The table does not sort or filter. Rows are
/// identified by their position, so a selection has to be mapped again when the
/// order changes.
///
/// It is one stop for Tab. The arrows, Home, End, Page Up and Page Down move from
/// cell to cell, the header included, and Ctrl or Cmd with Home or End go to the
/// first or last row. Space selects a row, Ctrl or Cmd with A selects all, Enter or
/// a double click activate one. On the header, Enter or Space sort, and Shift with
/// Left or Right resize the column.
///
/// In an [`editable`](DataTableColumn::editable) column, Enter, F2, a double click or
/// typing open a field in the cell. Enter saves and goes down, Tab saves and goes to the
/// next cell that can be edited, and Escape gives up.
///
/// ```
/// # use gpui::{Styled, px};
/// # use ruxtui::{DataTable, DataTableColumn, SortDirection};
/// DataTable::new("files", "Files", 10_000, |row, column, _window, _cx| match column {
///     0 => format!("File {row}"),
///     _ => format!("{row} KB"),
/// })
/// .column(DataTableColumn::new("Name").sortable())
/// .column(DataTableColumn::new("Size").width(px(120.)).align_end())
/// .sort(Some((0, SortDirection::Ascending)))
/// .on_sort(|(column, direction), _window, _cx| println!("{column} {direction:?}"))
/// .h(px(320.));
/// ```
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    label: SharedString,
    columns: Vec<DataTableColumn>,
    count: usize,
    render_cell: CellBuilder,
    sort: Option<(usize, SortDirection)>,
    selected: BTreeSet<usize>,
    multiple: bool,
    on_sort: Option<SortHandler>,
    on_resize: Option<ResizeHandler>,
    on_selection_change: Option<SelectionHandler>,
    on_activate: Option<ActivateHandler>,
    on_edit: Option<EditHandler>,
    edit_text: Option<EditText>,
    empty: Option<AnyElement>,
    style: StyleRefinement,
}

impl DataTable {
    /// Creates a table of `count` rows. `render_cell` builds the cell at a row and
    /// column, only when it is needed. A string makes a text cell, and
    /// [`TableCell::element`] holds any element. Screen readers announce `label`.
    /// The `id` must be unique in the window.
    pub fn new<C: Into<TableCell>>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        count: usize,
        render_cell: impl Fn(usize, usize, &mut Window, &mut App) -> C + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            columns: Vec::new(),
            count,
            render_cell: Rc::new(move |row, column, window, cx| {
                render_cell(row, column, window, cx).into()
            }),
            sort: None,
            selected: BTreeSet::new(),
            multiple: false,
            on_sort: None,
            on_resize: None,
            on_selection_change: None,
            on_activate: None,
            on_edit: None,
            edit_text: None,
            empty: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a column.
    pub fn column(mut self, column: impl Into<DataTableColumn>) -> Self {
        self.columns.push(column.into());
        self
    }

    /// Sets the column the rows are sorted by, which the header shows.
    pub fn sort(mut self, sort: Option<(usize, SortDirection)>) -> Self {
        self.sort = sort;
        self
    }

    /// Called with the column and direction the user asked for. The caller sorts.
    pub fn on_sort(
        mut self,
        handler: impl Fn(&(usize, SortDirection), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort = Some(Rc::new(handler));
        self
    }

    /// Sets the positions of the selected rows. Positions past the last row are
    /// ignored.
    pub fn selected(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.selected = rows.into_iter().collect();
        self
    }

    /// Lets the user select several rows, with a column of checkboxes. It needs
    /// [`on_selection_change`](Self::on_selection_change).
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Makes the rows selectable. Called with the new selection.
    pub fn on_selection_change(
        mut self,
        handler: impl Fn(&BTreeSet<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(handler));
        self
    }

    /// Called with a column and its new width while the user resizes it. The caller
    /// passes it to [`DataTableColumn::width`]. Without this, columns do not resize.
    pub fn on_resize(
        mut self,
        handler: impl Fn(&(usize, Pixels), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }

    /// Called with the row the user opened, with Enter or a double click.
    pub fn on_activate(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }

    /// Called with what the user typed in a cell of an
    /// [`editable`](DataTableColumn::editable) column, only when the text changed. The
    /// caller changes its data. In these columns, Enter and a double click edit instead of
    /// calling [`on_activate`](Self::on_activate).
    ///
    /// ```
    /// # use ruxtui::{DataTable, DataTableColumn, DataTableEdit};
    /// DataTable::new("stock", "Stock", 3, |row, _, _window, _cx| format!("Item {row}"))
    ///     .column(DataTableColumn::new("Name").editable())
    ///     .on_edit(|DataTableEdit { row, value, .. }, _window, _cx| println!("{row}: {value}"));
    /// ```
    pub fn on_edit(
        mut self,
        handler: impl Fn(&DataTableEdit, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    /// Sets the text that the field starts with, by row and column. Without it, it is the
    /// text of the cell. Use it when the cell shows something else, such as a price with
    /// its currency.
    pub fn edit_text<T: Into<SharedString>>(
        mut self,
        text: impl Fn(usize, usize, &mut Window, &mut App) -> T + 'static,
    ) -> Self {
        self.edit_text = Some(Rc::new(move |row, column, window, cx| {
            text(row, column, window, cx).into()
        }));
        self
    }

    /// Shown under the header while there are no rows.
    pub fn empty(mut self, content: impl IntoElement) -> Self {
        self.empty = Some(content.into_any_element());
        self
    }
}

impl Styled for DataTable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Cell that the keyboard is on.
#[derive(Clone, Copy, PartialEq)]
struct Cursor {
    /// 0 is the header, and row `n` is line `n + 1`.
    line: usize,
    /// Counts the column of checkboxes.
    column: usize,
}

#[derive(Clone, Copy)]
struct Drag {
    /// Column on screen.
    column: usize,
    pointer: Pixels,
    width: Pixels,
}

struct State {
    cursor: Cursor,
    /// Header cells of the last frame, which have the widths of the columns.
    cells: Vec<Bounds<Pixels>>,
    drag: Option<Drag>,
    editing: Option<Editing>,
}

/// What the header, the rows and the event handlers need.
#[derive(Clone)]
struct Behavior {
    columns: Rc<[DataTableColumn]>,
    count: usize,
    sort: Option<(usize, SortDirection)>,
    selected: Rc<BTreeSet<usize>>,
    multiple: bool,
    on_sort: Option<SortHandler>,
    on_resize: Option<ResizeHandler>,
    on_selection_change: Option<SelectionHandler>,
    on_activate: Option<ActivateHandler>,
    on_edit: Option<EditHandler>,
    edit_text: EditText,
    focus: FocusHandle,
    state: Entity<State>,
    rows: UniformListScrollHandle,
    row_height: Pixels,
}

impl Behavior {
    fn has_checkboxes(&self) -> bool {
        self.multiple && self.on_selection_change.is_some()
    }

    /// Columns on screen, the one of checkboxes included.
    fn column_count(&self) -> usize {
        self.columns.len() + usize::from(self.has_checkboxes())
    }

    /// Index in the order of [`DataTable::column`], or `None` for the checkboxes.
    fn data_column(&self, column: usize) -> Option<usize> {
        column.checked_sub(usize::from(self.has_checkboxes()))
    }

    fn total_width(&self) -> Pixels {
        let checkboxes = if self.has_checkboxes() {
            CHECKBOX_WIDTH
        } else {
            0.
        };
        self.columns
            .iter()
            .fold(px(checkboxes), |total, column| total + column.base_width())
    }

    fn cursor(&self, cx: &App) -> Cursor {
        let cursor = self.state.read(cx).cursor;
        Cursor {
            line: cursor.line.min(self.count),
            column: cursor.column.min(self.column_count().saturating_sub(1)),
        }
    }

    fn set_cursor(&self, cursor: Cursor, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            if state.cursor != cursor {
                state.cursor = cursor;
                cx.notify();
            }
        });
    }

    /// Moves the cursor and scrolls as little as possible to show it.
    fn move_to(&self, cursor: Cursor, window: &mut Window, cx: &mut App) {
        self.set_cursor(cursor, cx);
        if let Some(row) = cursor.line.checked_sub(1) {
            self.rows.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        let scroll = self.rows.0.borrow().base_handle.clone();
        if let Some(cell) = self.state.read(cx).cells.get(cursor.column)
            && self.count > 0
        {
            let shift = shift_into_view(*cell, scroll.bounds(), Axis::Horizontal);
            let mut offset = scroll.offset();
            offset.x = (offset.x + shift).min(Pixels::ZERO);
            scroll.set_offset(offset);
        }
        window.refresh();
    }

    /// Rows that fit in the view, at least one.
    fn page(&self) -> usize {
        self.rows.0.borrow().last_item_size.map_or(1, |size| {
            // Layout rounds to the device pixel, which must not cost a row.
            ((size.item.height / self.row_height + 0.01) as usize).max(1)
        })
    }

    fn all_selected(&self) -> Toggled {
        match self.selected.range(..self.count).count() {
            0 => Toggled::False,
            selected if selected == self.count => Toggled::True,
            _ => Toggled::Mixed,
        }
    }

    fn change_selection(&self, selected: BTreeSet<usize>, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_selection_change
            && *self.selected != selected
        {
            on_change(&selected, window, cx);
        }
    }

    fn toggle_all(&self, window: &mut Window, cx: &mut App) {
        if self.count == 0 {
            return;
        }
        let selected = match self.all_selected() {
            Toggled::True => BTreeSet::new(),
            _ => (0..self.count).collect(),
        };
        self.change_selection(selected, window, cx);
    }

    fn toggle_row(&self, row: usize, window: &mut Window, cx: &mut App) {
        let mut selected = (*self.selected).clone();
        if !selected.remove(&row) {
            if !self.multiple {
                selected.clear();
            }
            selected.insert(row);
        }
        self.change_selection(selected, window, cx);
    }

    fn sort_by(&self, column: usize, window: &mut Window, cx: &mut App) {
        if let Some(on_sort) = &self.on_sort
            && self.columns[column].sortable
        {
            let direction = match self.sort {
                Some((sorted, direction)) if sorted == column => direction.reversed(),
                _ => SortDirection::Ascending,
            };
            on_sort(&(column, direction), window, cx);
        }
    }

    fn resize(&self, column: usize, width: Pixels, window: &mut Window, cx: &mut App) {
        let spec = &self.columns[column];
        let width = width.max(spec.min_width);
        if let Some(on_resize) = &self.on_resize
            && spec.width != Some(width)
        {
            on_resize(&(column, width), window, cx);
        }
    }

    /// Width of a column on screen.
    fn measured(&self, column: usize, cx: &App) -> Option<Pixels> {
        let cells = &self.state.read(cx).cells;
        cells.get(column).map(|cell| cell.size.width)
    }

    /// What Enter does on a cell.
    fn activate(&self, at: Cursor, window: &mut Window, cx: &mut App) {
        match (at.line.checked_sub(1), self.data_column(at.column)) {
            (None, Some(column)) => self.sort_by(column, window, cx),
            (None, None) => self.toggle_all(window, cx),
            (Some(row), None) => self.toggle_row(row, window, cx),
            (Some(row), Some(_)) => {
                if self.edit(at, None, window, cx) {
                    return;
                }
                if let Some(on_activate) = &self.on_activate {
                    on_activate(&row, window, cx);
                }
            }
        }
    }

    /// Shift with Left or Right on a header cell.
    fn step_width(&self, key: &str, at: Cursor, window: &mut Window, cx: &mut App) -> bool {
        let step = match key {
            "left" => -RESIZE_STEP,
            "right" => RESIZE_STEP,
            _ => return false,
        };
        let Some(column) = self.data_column(at.column) else {
            return false;
        };
        if at.line != 0 || self.on_resize.is_none() {
            return false;
        }
        let width = self.columns[column].width;
        if let Some(width) = width.or_else(|| self.measured(at.column, cx)) {
            self.resize(column, width + px(step), window, cx);
        }
        true
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let key = keystroke.key.as_str();
        let at = self.cursor(cx);
        let Some(last_column) = self.column_count().checked_sub(1) else {
            return;
        };
        let single = modifiers.number_of_modifiers() == 1;
        if self.is_editing(cx) {
            if key == "escape" {
                self.cancel_edit(window, cx);
                cx.stop_propagation();
            }
            return;
        }

        if modifiers.shift && single {
            if !self.step_width(key, at, window, cx) {
                return;
            }
        } else if modifiers.secondary(cx) && single {
            match key {
                "a" if self.has_checkboxes() => self.toggle_all(window, cx),
                "home" => {
                    let line = self.count.min(1);
                    self.move_to(Cursor { line, column: 0 }, window, cx);
                }
                "end" => {
                    let end = Cursor {
                        line: self.count,
                        column: last_column,
                    };
                    self.move_to(end, window, cx);
                }
                _ => return,
            }
        } else if modifiers.modified() {
            return;
        } else if let "left" | "right" | "home" | "end" = key {
            let column = match key {
                "left" => at.column.saturating_sub(1),
                "right" => (at.column + 1).min(last_column),
                "home" => 0,
                _ => last_column,
            };
            self.move_to(Cursor { column, ..at }, window, cx);
        } else if let Some(line) = destination(key, Some(at.line), self.count + 1, self.page()) {
            self.move_to(Cursor { line, ..at }, window, cx);
        } else if let "enter" | "space" = key {
            match at.line.checked_sub(1) {
                _ if event.is_held => {}
                Some(row) if key == "space" => self.toggle_row(row, window, cx),
                _ => self.activate(at, window, cx),
            }
        } else if key == "f2" {
            if !self.edit(at, None, window, cx) {
                return;
            }
        } else if let Some(typed) = &keystroke.key_char
            && !typed.chars().any(char::is_control)
        {
            if !self.edit(at, Some(typed), window, cx) {
                return;
            }
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// Marks the cell that the keyboard is on.
    fn mark(&self, cell: Stateful<Div>, at: Cursor, ring: bool, cx: &App) -> Stateful<Div> {
        if self.cursor(cx) != at {
            return cell;
        }
        cell.aria_active_descendant().when(ring, |this| {
            this.child(focus::inner_ring(cx.theme().colors.ring).inset_0())
        })
    }

    fn header_cell(&self, column: usize, focus_visible: bool, cx: &App) -> Stateful<Div> {
        let colors = &cx.theme().colors;
        let hover = colors.muted.opacity(0.5);
        let data = self.data_column(column);
        let spec = data.map(|data| &self.columns[data]);
        let at = Cursor { line: 0, column };
        let click = self.clone();
        let state = self.state.clone();
        let cell = spec
            .map_or_else(checkbox_cell, DataTableColumn::cell)
            .id(column)
            .role(Role::ColumnHeader)
            .aria_column_index(column + 1)
            .debug_selector(move || format!("ruxtui-header-{column}"))
            .on_click(move |_, window, cx| {
                click.set_cursor(at, cx);
                click.activate(at, window, cx);
            })
            .child(
                canvas(
                    move |bounds, _, cx| {
                        state.update(cx, |state, _| {
                            if let Some(cell) = state.cells.get_mut(column) {
                                *cell = bounds;
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        let cell = match spec {
            None => cell
                .aria_label("Select all rows")
                .aria_toggled(self.all_selected())
                .cursor_pointer()
                .child(checkbox::indicator(self.all_selected(), false, cx)),
            Some(spec) => {
                let sorted = self.sort.filter(|(sorted, _)| Some(*sorted) == data);
                let sortable = spec.sortable && self.on_sort.is_some();
                let (icon, color) = match sorted {
                    Some((_, SortDirection::Ascending)) => (IconName::ArrowUp, colors.foreground),
                    Some((_, SortDirection::Descending)) => {
                        (IconName::ArrowDown, colors.foreground)
                    }
                    None => (IconName::ChevronsUpDown, colors.muted_foreground),
                };
                let icon = (sortable || sorted.is_some())
                    .then(|| Icon::new(icon).size(rems(0.875)).color(color));
                cell.aria_label(spec.title.clone())
                    .when_some(sorted, |this, (_, direction)| {
                        this.aria_description(match direction {
                            SortDirection::Ascending => "Sorted ascending",
                            SortDirection::Descending => "Sorted descending",
                        })
                    })
                    .when(sortable, |this| {
                        this.cursor_pointer().hover(move |style| style.bg(hover))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::XS)
                            .min_w_0()
                            .when(spec.align_end, |this| this.flex_row_reverse())
                            .child(div().truncate().child(spec.title.clone()))
                            .children(icon),
                    )
            }
        };

        let cell = self.mark(cell, at, focus_visible, cx);
        match data {
            Some(data) if self.on_resize.is_some() => cell
                .aria_keyshortcuts("Shift+ArrowLeft Shift+ArrowRight")
                .child(self.resize_handle(column, data, cx)),
            _ => cell,
        }
    }

    fn header(&self, focus_visible: bool, cx: &App) -> Stateful<Div> {
        div()
            .id("header")
            .role(Role::Row)
            .aria_row_index(1)
            .flex()
            .w_full()
            .h_full()
            .min_w(self.total_width())
            .font_weight(weight::MEDIUM)
            .children(
                (0..self.column_count()).map(|column| self.header_cell(column, focus_visible, cx)),
            )
    }

    fn resize_handle(&self, column: usize, data: usize, cx: &App) -> impl IntoElement + use<> {
        let colors = &cx.theme().colors;
        let dragged = self
            .state
            .read(cx)
            .drag
            .is_some_and(|drag| drag.column == column);
        let (line, active) = (colors.border, colors.ring);
        let press = self.clone();
        let group = SharedString::from(format!("resize-{column}"));
        div()
            .id("resize")
            .group(group.clone())
            .debug_selector(move || format!("ruxtui-resize-{data}"))
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(HANDLE_WIDTH))
            .flex()
            .justify_end()
            .cursor(CursorStyle::ResizeColumn)
            .occlude()
            // The header cell under it must not take the press as a click.
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    if let Some(width) = press.measured(column, cx) {
                        let pointer = event.position.x;
                        press.state.update(cx, |state, cx| {
                            state.drag = Some(Drag {
                                column,
                                pointer,
                                width,
                            });
                            cx.notify();
                        });
                    }
                },
            )
            .child(
                div()
                    .w(px(1.))
                    .h_full()
                    .bg(if dragged { active } else { line })
                    .group_hover(group, move |style| style.bg(active)),
            )
    }

    /// Follows a drag. It listens on the window so that the drag goes on when the
    /// pointer leaves the handle.
    fn listen_to_drag(self, window: &mut Window) {
        let release = self.state.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            let Some(drag) = self.state.read(cx).drag else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                // The button was released outside the window.
                return end_drag(&self.state, cx);
            }
            if let Some(column) = self.data_column(drag.column)
                && column < self.columns.len()
            {
                let width = drag.width + (event.position.x - drag.pointer);
                self.resize(column, width, window, cx);
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && release.read(cx).drag.is_some() {
                end_drag(&release, cx);
            }
        });
    }

    fn row(
        &self,
        row: usize,
        render_cell: &CellBuilder,
        focus_visible: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let selectable = self.on_selection_change.is_some();
        let selected = selectable && self.selected.contains(&row);
        let line = row + 1;
        let mut cells = Vec::with_capacity(self.column_count());
        for column in 0..self.column_count() {
            let data = self.data_column(column);
            let content = data.map(|data| render_cell(row, data, window, cx));
            let field = data.and_then(|data| self.field(row, data, cx));
            let at = Cursor { line, column };
            let click = self.clone();
            let cell = data
                .map_or_else(checkbox_cell, |data| self.columns[data].cell())
                .id(column)
                .role(Role::GridCell)
                .aria_column_index(column + 1)
                .debug_selector(move || format!("ruxtui-cell-{row}-{column}"))
                .when(field.is_none(), |this| {
                    this.on_click(move |event, window, cx| {
                        click.set_cursor(at, cx);
                        if click.data_column(column).is_none() {
                            return click.toggle_row(row, window, cx);
                        }
                        if !click.multiple && !click.selected.contains(&row) {
                            click.toggle_row(row, window, cx);
                        }
                        if event.click_count() == 2 {
                            click.activate(at, window, cx);
                        }
                    })
                });
            let cell = match content {
                Some(content) => cell
                    .when_some(content.text, |this, text| this.aria_label(text))
                    .child(div().min_w_0().overflow_hidden().child(content.content)),
                None => cell
                    .aria_label(format!("Select row {line}"))
                    .aria_toggled(toggled(selected))
                    .cursor_pointer()
                    .child(checkbox::indicator(toggled(selected), false, cx)),
            };
            cells.push(self.mark(cell, at, focus_visible, cx).children(field));
        }

        let colors = &cx.theme().colors;
        let hover = colors.muted.opacity(0.5);
        div()
            .id(row)
            .role(Role::Row)
            // The header is the first row.
            .aria_row_index(line + 1)
            .debug_selector(move || format!("ruxtui-row-{row}"))
            .relative()
            .w_full()
            // The cells are out of the flow, so that long text does not widen the row.
            .min_w(self.total_width())
            .h(self.row_height)
            .when(line < self.count, |this| {
                this.border_b_1().border_color(colors.border)
            })
            .when(selectable, |this| {
                this.aria_selected(selected)
                    .when(!self.multiple, |this| this.cursor_pointer())
            })
            .map(|this| {
                if selected {
                    this.bg(colors.muted)
                } else {
                    this.hover(move |style| style.bg(hover))
                }
            })
            .child(div().absolute().inset_0().flex().children(cells))
    }
}

fn end_drag(state: &Entity<State>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.drag = None;
        cx.notify();
    });
}

impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let state = window.use_keyed_state((id.clone(), "table"), cx, |_, _| State {
            cursor: Cursor { line: 1, column: 0 },
            cells: Vec::new(),
            drag: None,
            editing: None,
        });
        let rows = window
            .use_keyed_state((id.clone(), "rows"), cx, |_, _| {
                UniformListScrollHandle::new()
            })
            .read(cx)
            .clone();
        let scroll = rows.0.borrow().base_handle.clone();
        let scrolling = Scrolling::new(&id, ScrollAxes::Both, window, cx);
        scrolling.follow(&scroll, cx);

        let focus = focus::handle(&id, window, cx).tab_stop(!self.columns.is_empty());
        let render_cell = self.render_cell;
        let edit_text = self.edit_text.unwrap_or_else(|| {
            let render_cell = render_cell.clone();
            Rc::new(move |row, column, window, cx| {
                render_cell(row, column, window, cx)
                    .text
                    .unwrap_or_default()
            })
        });
        let behavior = Behavior {
            columns: self.columns.into(),
            count: self.count,
            sort: self.sort,
            selected: Rc::new(self.selected),
            multiple: self.multiple,
            on_sort: self.on_sort,
            on_resize: self.on_resize,
            on_selection_change: self.on_selection_change,
            on_activate: self.on_activate,
            on_edit: self.on_edit,
            edit_text,
            focus: focus.clone(),
            state: state.clone(),
            rows: rows.clone(),
            row_height: rems(2.25).to_pixels(window.rem_size()) + px(1.),
        };
        let column_count = behavior.column_count();
        state.update(cx, |state, _| {
            state.cells.resize(column_count, Bounds::default());
        });

        let focus_visible = focus::is_visible(&focus, window);
        let border = cx.theme().colors.border;

        // The header does not scroll by itself: it follows the rows. Their offset is
        // only clamped when they are laid out, later in this frame.
        let view = scroll.bounds().size.width;
        let limit = (behavior.total_width() - view).max(Pixels::ZERO);
        let x = if self.count == 0 || view == Pixels::ZERO {
            Pixels::ZERO
        } else {
            scroll.offset().x.clamp(-limit, Pixels::ZERO)
        };
        let header = div()
            .flex_none()
            .h(rems(2.5))
            .overflow_hidden()
            .border_b_1()
            .border_color(border)
            .child(behavior.header(focus_visible, cx).ml(x));

        let body = if self.count == 0 {
            div().children(self.empty).into_any_element()
        } else {
            let builder = behavior.clone();
            let mut list = uniform_list("rows", self.count, move |range, window, cx| {
                range
                    .map(|row| builder.row(row, &render_cell, focus_visible, window, cx))
                    .collect()
            })
            .with_sizing_behavior(ListSizingBehavior::Infer)
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .track_scroll(&rows)
            .flex_auto()
            .min_h_0()
            .w_full();
            list.style().restrict_scroll_to_axis = Some(true);
            let wheel = scrolling.clone();
            div()
                .id("body")
                .relative()
                .flex()
                .flex_col()
                .flex_auto()
                .min_h_0()
                // Runs after the rows have moved, because it is behind them.
                .on_scroll(move |_, _, cx| wheel.after_wheel(cx))
                .child(list)
                .child(scrolling.bars(&focus))
                .into_any_element()
        };

        let radius = self
            .style
            .corner_radii
            .top_left
            .map_or(Pixels::ZERO, |radius: AbsoluteLength| {
                radius.to_pixels(window.rem_size())
            });
        let mut table = div()
            .id(id)
            .role(Role::Grid)
            .aria_label(self.label)
            .aria_row_count(self.count + 1)
            .aria_column_count(column_count)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(radius)
            .text_token(text::BASE);
        table.style().refine(&self.style);
        let keys = behavior.clone();
        let count = behavior.count;
        // Runs after the rows are laid out, which may have clamped their offset.
        let settle = canvas(
            move |_, window, cx| {
                if count > 0 && view > Pixels::ZERO && scroll.offset().x != x {
                    window.defer(cx, |window, _| window.refresh());
                }
            },
            move |_, _, window, _| behavior.listen_to_drag(window),
        );
        table
            .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
            .child(header)
            .child(body)
            .child(settle)
            // After the scrollbar, which would take its own request to be shown.
            .map(|this| focus::track(this, &focus, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeSet,
    };

    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press, size_of},
    };

    /// Header of 40px and eight rows of 37px, and a bit of the ninth.
    const HEIGHT: f32 = 340.;

    #[derive(Clone)]
    struct Probe {
        count: Rc<Cell<usize>>,
        width: Rc<Cell<f32>>,
        multiple: Rc<Cell<bool>>,
        sort: Rc<Cell<Option<(usize, SortDirection)>>>,
        sorts: Rc<RefCell<Vec<(usize, SortDirection)>>>,
        selected: Rc<RefCell<BTreeSet<usize>>>,
        changes: Rc<Cell<usize>>,
        activated: Rc<RefCell<Vec<usize>>>,
        widths: Rc<RefCell<[Option<Pixels>; 3]>>,
        /// Rows built since the last [`Probe::built`].
        built: Rc<RefCell<BTreeSet<usize>>>,
    }

    impl Probe {
        fn new(count: usize) -> Self {
            Self {
                count: Rc::new(Cell::new(count)),
                width: Rc::new(Cell::new(400.)),
                multiple: Rc::default(),
                sort: Rc::default(),
                sorts: Rc::default(),
                selected: Rc::default(),
                changes: Rc::default(),
                activated: Rc::default(),
                widths: Rc::new(RefCell::new([None, None, Some(px(100.))])),
                built: Rc::default(),
            }
        }

        fn multiple(count: usize) -> Self {
            let probe = Self::new(count);
            probe.multiple.set(true);
            probe
        }

        fn table(&self) -> DataTable {
            let probe = self.clone();
            let widths = *self.widths.borrow();
            let columns = [
                DataTableColumn::new("Name").sortable().min_width(px(80.)),
                DataTableColumn::new("Email").min_width(px(80.)),
                DataTableColumn::new("Total").sortable().align_end(),
            ];
            let built = self.built.clone();
            let mut table = DataTable::new(
                "people",
                "People",
                self.count.get(),
                move |row, column, _, _| {
                    built.borrow_mut().insert(row);
                    format!("Cell {row}.{column}")
                },
            );
            for (mut column, width) in columns.into_iter().zip(widths) {
                if let Some(width) = width {
                    column = column.width(width);
                }
                table = table.column(column);
            }
            let (sorted, selection, opened, resized) =
                (probe.clone(), probe.clone(), probe.clone(), probe.clone());
            table
                .sort(self.sort.get())
                .on_sort(move |sort, window, _| {
                    sorted.sort.set(Some(*sort));
                    sorted.sorts.borrow_mut().push(*sort);
                    window.refresh();
                })
                .multiple(self.multiple.get())
                .selected(self.selected.borrow().clone())
                .on_selection_change(move |selected, window, _| {
                    *selection.selected.borrow_mut() = selected.clone();
                    selection.changes.set(selection.changes.get() + 1);
                    window.refresh();
                })
                .on_activate(move |row, _, _| opened.activated.borrow_mut().push(*row))
                .on_resize(move |(column, width), window, _| {
                    resized.widths.borrow_mut()[*column] = Some(*width);
                    window.refresh();
                })
                .empty(div().debug_selector(|| "empty".into()).h(px(50.)))
                .w(px(self.width.get()))
                .h(px(HEIGHT))
        }

        fn open<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            let probe = self.clone();
            let cx = draw(cx, move || {
                div()
                    .child(probe.table())
                    .child(Button::new("next", "Next"))
            });
            redraw(cx);
            cx
        }

        /// Rows built by one frame.
        fn built(&self, cx: &mut VisualTestContext) -> BTreeSet<usize> {
            self.built.borrow_mut().clear();
            redraw(cx);
            self.built.borrow().clone()
        }

        fn selection(&self) -> Vec<usize> {
            self.selected.borrow().iter().copied().collect()
        }
    }

    fn redraw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn left(cx: &mut VisualTestContext, selector: &'static str) -> f32 {
        cx.debug_bounds(selector).expect("painted").left().into()
    }

    fn wheel(cx: &mut VisualTestContext, x: f32, y: f32) {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(x), px(y))),
            ..Default::default()
        });
        redraw(cx);
    }

    fn double_click(cx: &mut VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).expect("painted").center();
        for click_count in 1..=2 {
            cx.simulate_event(MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
        }
    }

    fn accessibility_tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        redraw(cx);
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn only_builds_the_rows_on_screen(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        assert_eq!(size_of(cx, "ruxtui-row-0"), (400., 37.));
        assert_eq!(probe.built(cx), (0..9).collect());
        wheel(cx, 0., -37. * 500.);
        let built = probe.built(cx);
        assert_eq!(built.len(), 10, "nine on screen and the measured one");
        assert!(built.contains(&508) && !built.contains(&499));
        assert!(cx.debug_bounds("ruxtui-row-499").is_none());
        cx.simulate_keystrokes("tab secondary-end");
        assert!(probe.built(cx).contains(&9_999));
        assert!(probe.built(cx).len() <= 10);
    }

    #[gpui::test]
    fn columns_share_the_width_and_line_up_with_the_header(cx: &mut TestAppContext) {
        let probe = Probe::new(5);
        let cx = probe.open(cx);
        for (column, width) in [(0, 150.), (1, 150.), (2, 100.)] {
            let header = ["ruxtui-header-0", "ruxtui-header-1", "ruxtui-header-2"][column];
            let cell = ["ruxtui-cell-0-0", "ruxtui-cell-0-1", "ruxtui-cell-0-2"][column];
            assert_eq!(size_of(cx, header).0, width);
            assert_eq!(size_of(cx, cell).0, width);
            assert_eq!(left(cx, header), left(cx, cell));
        }
    }

    #[gpui::test]
    fn the_header_stays_and_moves_sideways_with_the_rows(cx: &mut TestAppContext) {
        let probe = Probe::new(100);
        probe.width.set(160.);
        let cx = probe.open(cx);
        let top = cx.debug_bounds("ruxtui-header-0").unwrap().top();
        assert_eq!(size_of(cx, "ruxtui-row-0").0, 260.);
        wheel(cx, 0., -74.);
        assert_eq!(cx.debug_bounds("ruxtui-header-0").unwrap().top(), top);
        wheel(cx, -1000., 0.);
        assert_eq!(left(cx, "ruxtui-header-0"), -100.);
        assert_eq!(left(cx, "ruxtui-cell-3-0"), -100.);
    }

    #[gpui::test]
    fn the_header_keeps_up_when_the_table_widens(cx: &mut TestAppContext) {
        let probe = Probe::new(100);
        probe.width.set(160.);
        let cx = probe.open(cx);
        wheel(cx, -1000., 0.);
        probe.width.set(200.);
        redraw(cx);
        assert_eq!(left(cx, "ruxtui-cell-0-0"), -60.);
        assert_eq!(left(cx, "ruxtui-header-0"), -60.);
    }

    #[gpui::test]
    fn the_keyboard_brings_columns_into_view(cx: &mut TestAppContext) {
        let probe = Probe::new(100);
        probe.width.set(160.);
        let cx = probe.open(cx);
        press(cx, "tab end");
        redraw(cx);
        assert_eq!(left(cx, "ruxtui-header-2"), 60.);
        press(cx, "home");
        redraw(cx);
        assert_eq!(left(cx, "ruxtui-header-0"), 0.);
    }

    #[gpui::test]
    fn a_click_on_a_header_sorts(cx: &mut TestAppContext) {
        let probe = Probe::new(5);
        let cx = probe.open(cx);
        for header in [
            "ruxtui-header-0",
            "ruxtui-header-0",
            "ruxtui-header-0",
            "ruxtui-header-1",
            "ruxtui-header-2",
        ] {
            click(cx, header);
        }
        use SortDirection::{Ascending, Descending};
        assert_eq!(
            *probe.sorts.borrow(),
            [
                (0, Ascending),
                (0, Descending),
                (0, Ascending),
                (2, Ascending)
            ]
        );
        assert!(probe.selected.borrow().is_empty());
    }

    #[gpui::test]
    fn the_keyboard_moves_from_cell_to_cell_and_to_the_header(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        press(cx, "tab enter");
        for (keys, row) in [
            ("down enter", 1),
            ("pagedown enter", 9),
            ("pageup enter", 1),
            ("secondary-end enter", 9_999),
            ("up right enter", 9_998),
            ("secondary-home enter", 0),
        ] {
            cx.simulate_keystrokes(keys);
            assert_eq!(probe.activated.borrow().last(), Some(&row), "{keys}");
        }
        press(cx, "up end enter");
        assert_eq!(*probe.sorts.borrow(), [(2, SortDirection::Ascending)]);
        press(cx, "left left space");
        assert_eq!(probe.sorts.borrow()[1], (0, SortDirection::Ascending));
        let activated = probe.activated.borrow().len();
        cx.simulate_keystrokes("up left a secondary-a ctrl-b alt-down shift-down escape");
        assert_eq!(probe.activated.borrow().len(), activated);
        assert!(probe.selected.borrow().is_empty());
    }

    #[gpui::test]
    fn one_row_is_selected_at_a_time(cx: &mut TestAppContext) {
        let probe = Probe::new(5);
        let cx = probe.open(cx);
        click(cx, "ruxtui-cell-1-0");
        click(cx, "ruxtui-cell-1-1");
        assert_eq!((probe.selection(), probe.changes.get()), (vec![1], 1));
        click(cx, "ruxtui-cell-3-0");
        assert_eq!(probe.selection(), [3]);
        press(cx, "space");
        assert!(probe.selection().is_empty());
        press(cx, "down space");
        assert_eq!(probe.selection(), [4]);
        cx.simulate_keystrokes("secondary-a");
        assert_eq!(probe.selection(), [4]);
    }

    #[gpui::test]
    fn checkboxes_select_several_rows(cx: &mut TestAppContext) {
        let probe = Probe::multiple(5);
        let cx = probe.open(cx);
        assert_eq!(size_of(cx, "ruxtui-cell-0-0").0, 32.);
        click(cx, "ruxtui-cell-1-0");
        click(cx, "ruxtui-cell-3-0");
        assert_eq!(probe.selection(), [1, 3]);
        click(cx, "ruxtui-cell-2-1");
        assert_eq!(probe.selection(), [1, 3], "only the checkbox selects");
        press(cx, "space");
        assert_eq!(probe.selection(), [1, 2, 3]);
        click(cx, "ruxtui-header-0");
        assert_eq!(probe.selection(), [0, 1, 2, 3, 4]);
        click(cx, "ruxtui-header-0");
        assert!(probe.selection().is_empty());
        cx.simulate_keystrokes("secondary-a");
        assert_eq!(probe.selection().len(), 5);
        press(cx, "enter");
        assert!(probe.selection().is_empty(), "Enter on the select all box");
        press(cx, "down enter down space");
        assert_eq!(probe.selection(), [0, 1]);
        double_click(cx, "ruxtui-cell-4-0");
        assert!(probe.activated.borrow().is_empty());
    }

    #[gpui::test]
    fn a_double_click_activates(cx: &mut TestAppContext) {
        let probe = Probe::new(5);
        let cx = probe.open(cx);
        double_click(cx, "ruxtui-cell-2-1");
        assert_eq!(*probe.activated.borrow(), [2]);
        assert_eq!(probe.selection(), [2]);
    }

    #[gpui::test]
    fn dragging_an_edge_resizes_the_column(cx: &mut TestAppContext) {
        let probe = Probe::new(5);
        let cx = probe.open(cx);
        let start = cx.debug_bounds("ruxtui-resize-0").unwrap().center();
        let none = Modifiers::default();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        let to = start + point(px(30.), px(200.));
        cx.simulate_mouse_move(to, Some(MouseButton::Left), none);
        redraw(cx);
        assert_eq!(size_of(cx, "ruxtui-header-0").0, 180.);
        assert_eq!(size_of(cx, "ruxtui-cell-0-0").0, 180.);
        let back = start - point(px(500.), px(0.));
        cx.simulate_mouse_move(back, Some(MouseButton::Left), none);
        redraw(cx);
        assert_eq!(
            size_of(cx, "ruxtui-header-0").0,
            80.,
            "not under the minimum"
        );
        cx.simulate_mouse_up(back, MouseButton::Left, none);
        cx.simulate_mouse_move(to, None, none);
        assert_eq!(probe.widths.borrow()[0], Some(px(80.)));
        assert!(probe.sorts.borrow().is_empty(), "a drag is not a click");

        let start = cx.debug_bounds("ruxtui-resize-0").unwrap().center();
        cx.simulate_mouse_down(start, MouseButton::Left, none);
        // Released outside the window.
        cx.simulate_mouse_move(to, None, none);
        cx.simulate_mouse_move(to, Some(MouseButton::Left), none);
        assert_eq!(probe.widths.borrow()[0], Some(px(80.)));
    }

    #[gpui::test]
    fn shift_and_the_arrows_resize_from_the_header(cx: &mut TestAppContext) {
        let probe = Probe::multiple(5);
        let cx = probe.open(cx);
        press(cx, "tab shift-right right shift-right");
        assert_eq!(*probe.widths.borrow(), [None, None, Some(px(100.))]);
        press(cx, "up left shift-right right shift-right shift-up");
        redraw(cx);
        assert_eq!(probe.widths.borrow()[0], Some(px(150.)));
        press(
            cx,
            "right right shift-left shift-left shift-left shift-left shift-left",
        );
        assert_eq!(probe.widths.borrow()[2], Some(px(48.)));
    }

    #[gpui::test]
    fn columns_stay_put_without_a_resize_handler(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            DataTable::new("files", "Files", 3, |row, _, _, _| format!("{row}"))
                .column("Name")
                .w(px(200.))
        });
        assert!(cx.debug_bounds("ruxtui-resize-0").is_none());
        assert_eq!(size_of(cx, "subject"), (200., 40. + 3. * 37.));
        press(cx, "tab up shift-right space enter down space enter");
    }

    #[gpui::test]
    fn no_rows_show_the_empty_slot(cx: &mut TestAppContext) {
        let probe = Probe::multiple(0);
        let cx = probe.open(cx);
        assert!(cx.debug_bounds("empty").is_some());
        cx.simulate_keystrokes("tab down enter secondary-a secondary-end pagedown");
        click(cx, "ruxtui-header-0");
        assert_eq!(probe.changes.get(), 0);
        assert!(probe.activated.borrow().is_empty());
        press(cx, "right enter");
        assert_eq!(probe.sorts.borrow().len(), 1);
    }

    #[gpui::test]
    fn a_table_without_columns_takes_no_focus(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            DataTable::new("none", "None", 3, |_, _, _, _| "").w(px(200.))
        });
        cx.update(|window, cx| {
            window.focus_next(cx);
            assert!(window.focused(cx).is_none());
        });
    }

    #[gpui::test]
    fn the_table_is_one_stop_for_tab(cx: &mut TestAppContext) {
        let probe = Probe::new(10_000);
        let cx = probe.open(cx);
        press(cx, "tab down tab enter");
        assert!(probe.activated.borrow().is_empty(), "on the button");
        press(cx, "shift-tab enter");
        assert_eq!(*probe.activated.borrow(), [1]);
    }

    #[gpui::test]
    fn screen_readers_get_a_grid(cx: &mut TestAppContext) {
        let probe = Probe::multiple(10_000);
        probe.sort.set(Some((0, SortDirection::Descending)));
        probe.selected.borrow_mut().insert(0);
        let cx = probe.open(cx);
        press(cx, "tab");
        let tree = accessibility_tree(cx);
        for expected in [
            "\"Grid\"",
            "\"Row\"",
            "\"ColumnHeader\"",
            "\"GridCell\"",
            "\"row_count\": 10001",
            "\"column_count\": 4",
            "\"row_index\": 2",
            "\"selected\": true",
            "\"Sorted descending\"",
            "\"Select all rows\"",
            "\"Select row 1\"",
            "\"Cell 0.1\"",
            "Mixed",
        ] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "{tree}"
        );
        probe.sort.set(Some((0, SortDirection::Ascending)));
        assert!(accessibility_tree(cx).contains("\"Sorted ascending\""));
    }

    /// Two columns that can be edited around one that cannot.
    #[derive(Clone)]
    struct Sheet {
        cells: Rc<RefCell<Vec<[String; 3]>>>,
        edits: Rc<RefCell<Vec<DataTableEdit>>>,
        activated: Rc<Cell<usize>>,
    }

    impl Sheet {
        fn open(rows: usize, cx: &mut TestAppContext) -> (Self, &mut VisualTestContext) {
            let sheet = Self {
                cells: Rc::new(RefCell::new(
                    (0..rows)
                        .map(|row| ["a", "b", "c"].map(|column| format!("{column}{row}")))
                        .collect(),
                )),
                edits: Rc::default(),
                activated: Rc::default(),
            };
            let probe = sheet.clone();
            let cx = draw(cx, move || {
                div()
                    .child(probe.table())
                    .child(Button::new("next", "Next"))
            });
            redraw(cx);
            (sheet, cx)
        }

        fn table(&self) -> DataTable {
            let (shown, raw, edited, activated) =
                (self.clone(), self.clone(), self.clone(), self.clone());
            DataTable::new("sheet", "Sheet", self.cells.borrow().len(), {
                move |row, column, _, _| {
                    let text = shown.cells.borrow()[row][column].clone();
                    if column == 2 {
                        format!("${text}")
                    } else {
                        text
                    }
                }
            })
            .column(DataTableColumn::new("A").editable())
            .column("B")
            .column(DataTableColumn::new("C").editable())
            .edit_text(move |row, column, _, _| raw.cells.borrow()[row][column].clone())
            .on_edit(move |edit, window, _| {
                edited.cells.borrow_mut()[edit.row][edit.column] = edit.value.to_string();
                edited.edits.borrow_mut().push(edit.clone());
                window.refresh();
            })
            .on_activate(move |_, _, _| activated.activated.set(activated.activated.get() + 1))
            .w(px(400.))
            .h(px(HEIGHT))
        }

        fn edits(&self) -> Vec<(usize, usize, String)> {
            self.edits
                .borrow_mut()
                .drain(..)
                .map(|edit| (edit.row, edit.column, edit.value.to_string()))
                .collect()
        }
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        redraw(cx);
        cx.debug_bounds("ruxtui-cell-field").is_some()
    }

    #[gpui::test]
    fn enter_edits_a_cell_and_goes_down(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(3, cx);
        press(cx, "tab enter");
        assert!(is_open(cx));
        // The whole text is selected.
        cx.simulate_input("new");
        press(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(sheet.edits(), [(0, 0, "new".into())]);
        press(cx, "f2 end");
        cx.simulate_input("!");
        press(cx, "enter");
        assert_eq!(sheet.edits(), [(1, 0, "a1!".into())]);
        assert_eq!(sheet.activated.get(), 0);
    }

    #[gpui::test]
    fn typing_takes_the_place_of_the_text(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(3, cx);
        press(cx, "tab end x");
        assert!(is_open(cx));
        cx.simulate_input("yz");
        press(cx, "enter");
        assert_eq!(sheet.edits(), [(0, 2, "xyz".into())]);
    }

    #[gpui::test]
    fn escape_gives_up(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(3, cx);
        press(cx, "tab x escape");
        assert!(!is_open(cx));
        assert!(sheet.edits().is_empty());
        // The table has the focus again.
        press(cx, "down enter");
        cx.simulate_input("z");
        press(cx, "enter");
        assert_eq!(sheet.edits(), [(1, 0, "z".into())]);
    }

    #[gpui::test]
    fn an_edit_without_changes_says_nothing(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(3, cx);
        // The field starts with the text to edit, not with the one the cell shows.
        press(cx, "tab end enter enter");
        assert!(sheet.edits().is_empty());
    }

    #[gpui::test]
    fn tab_goes_through_the_cells_that_can_be_edited(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(2, cx);
        press(cx, "tab 1 tab 2 tab 3 tab 4 tab");
        assert_eq!(
            sheet.edits(),
            [
                (0, 0, "1".into()),
                (0, 2, "2".into()),
                (1, 0, "3".into()),
                (1, 2, "4".into()),
            ]
        );
        press(cx, "5 shift-tab 6 shift-tab 7 shift-tab 8 shift-tab");
        assert_eq!(
            sheet.edits(),
            [
                (1, 2, "5".into()),
                (1, 0, "6".into()),
                (0, 2, "7".into()),
                (0, 0, "8".into()),
            ]
        );
    }

    #[gpui::test]
    fn other_columns_and_the_header_do_not_edit(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(2, cx);
        press(cx, "tab right enter");
        assert!(!is_open(cx));
        assert_eq!(sheet.activated.get(), 1);
        press(cx, "x f2 home up f2 x enter");
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn a_click_elsewhere_saves(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(3, cx);
        double_click(cx, "ruxtui-cell-1-0");
        assert!(is_open(cx));
        cx.simulate_input("new");
        // A click in the field does not leave it.
        click(cx, "ruxtui-cell-field");
        assert!(is_open(cx));
        click(cx, "ruxtui-cell-2-1");
        assert!(!is_open(cx));
        assert_eq!(sheet.edits(), [(1, 0, "new".into())]);
    }

    #[gpui::test]
    fn scrolling_the_row_away_saves(cx: &mut TestAppContext) {
        let (sheet, cx) = Sheet::open(100, cx);
        press(cx, "tab x");
        wheel(cx, 0., -2000.);
        redraw(cx);
        assert_eq!(sheet.edits(), [(0, 0, "x".into())]);
        press(cx, "down y enter");
        assert_eq!(sheet.edits(), [(1, 0, "y".into())]);
    }
}
