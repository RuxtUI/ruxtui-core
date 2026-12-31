use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*,
};

use super::{Behavior, Cursor, State};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    components::{
        Input, focus,
        input::{SelectAll, Submit},
        text_editor::TextEditor as _,
    },
    tokens::space,
};

/// What the user typed in a cell of a [`DataTable`](super::DataTable).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataTableEdit {
    /// Position of the row.
    pub row: usize,
    /// Position of the column, in the order of [`DataTable::column`](super::DataTable::column).
    pub column: usize,
    /// The new text. The caller reads it and may refuse it.
    pub value: SharedString,
}

pub(super) type EditHandler = Rc<dyn Fn(&DataTableEdit, &mut Window, &mut App)>;
pub(super) type EditText = Rc<dyn Fn(usize, usize, &mut Window, &mut App) -> SharedString>;

/// The cell that the user is typing in.
pub(super) struct Editing {
    row: usize,
    /// In the order of the columns that the caller added.
    column: usize,
    /// Text it had at first.
    before: SharedString,
    input: Entity<Input>,
    _blur: Subscription,
}

impl Editing {
    /// What changed, if anything.
    fn result(&self, cx: &App) -> Option<DataTableEdit> {
        let value = self.input.read(cx).value().clone();
        (value != self.before).then_some(DataTableEdit {
            row: self.row,
            column: self.column,
            value,
        })
    }
}

/// Where the keyboard goes after a cell.
#[derive(Clone, Copy)]
enum Step {
    Down,
    Next,
    Previous,
}

impl Behavior {
    pub(super) fn is_editing(&self, cx: &App) -> bool {
        self.state.read(cx).editing.is_some()
    }

    pub(super) fn is_editable(&self, at: Cursor) -> bool {
        self.on_edit.is_some()
            && (1..=self.count).contains(&at.line)
            && self
                .data_column(at.column)
                .is_some_and(|column| self.columns[column].editable)
    }

    /// Opens a field in the cell. What the user `typed` takes the place of the text.
    pub(super) fn edit(
        &self,
        at: Cursor,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let (true, Some(column), Some(on_edit)) = (
            self.is_editable(at),
            self.data_column(at.column),
            &self.on_edit,
        ) else {
            return false;
        };
        self.move_to(at, window, cx);
        let row = at.line - 1;
        let before = (self.edit_text)(row, column, window, cx);
        let label = self.columns[column].title.clone();
        let value = typed.map_or_else(|| before.clone(), |typed| typed.to_owned().into());
        let input = cx.new(|cx| Input::new(label, cx).default_value(value));
        if typed.is_none() {
            input.update(cx, |input, cx| input.select_all(&SelectAll, window, cx));
        }
        let field = input.focus_handle(cx);
        window.focus(&field, cx);

        let (table, on_edit) = (self.focus.clone(), on_edit.clone());
        self.state.update(cx, |state, cx| {
            let left = field.clone();
            let blur = cx.on_blur(&field, window, move |state: &mut State, window, cx| {
                // Going to another window does not end the edit.
                if !window.is_window_active() {
                    return;
                }
                let Some(editing) = state.editing.take() else {
                    return;
                };
                cx.notify();
                // The row went out of view, and took the field with it.
                if left.is_focused(window) {
                    window.focus(&table, cx);
                }
                if let Some(edit) = editing.result(cx) {
                    let on_edit = on_edit.clone();
                    window.defer(cx, move |window, cx| on_edit(&edit, window, cx));
                }
            });
            state.editing = Some(Editing {
                row,
                column,
                before,
                input,
                _blur: blur,
            });
            cx.notify();
        });
        true
    }

    pub(super) fn cancel_edit(&self, window: &mut Window, cx: &mut App) {
        self.close(cx);
        window.focus(&self.focus, cx);
    }

    fn close(&self, cx: &mut App) -> Option<Editing> {
        self.state.update(cx, |state, cx| {
            cx.notify();
            state.editing.take()
        })
    }

    fn finish(&self, step: Step, window: &mut Window, cx: &mut App) {
        let at = self.cursor(cx);
        let Some(editing) = self.close(cx) else {
            return;
        };
        window.focus(&self.focus, cx);
        let next = match step {
            Step::Down => Cursor {
                line: (at.line + 1).min(self.count),
                ..at
            },
            Step::Next => self.next_editable(at).unwrap_or(at),
            Step::Previous => self.previous_editable(at).unwrap_or(at),
        };
        self.move_to(next, window, cx);
        if let (Some(edit), Some(on_edit)) = (editing.result(cx), &self.on_edit) {
            on_edit(&edit, window, cx);
        }
    }

    fn next_editable(&self, at: Cursor) -> Option<Cursor> {
        let columns = self.column_count();
        let line = at.line;
        (at.column + 1..columns)
            .map(|column| Cursor { line, column })
            .chain((0..columns).map(|column| Cursor {
                line: line + 1,
                column,
            }))
            .find(|at| self.is_editable(*at))
    }

    fn previous_editable(&self, at: Cursor) -> Option<Cursor> {
        let columns = self.column_count();
        let line = at.line;
        (0..at.column)
            .rev()
            .map(|column| Cursor { line, column })
            .chain((0..columns).rev().map(|column| Cursor {
                line: line.saturating_sub(1),
                column,
            }))
            .find(|at| self.is_editable(*at))
    }

    /// The field, when the user is typing in this cell.
    pub(super) fn field(&self, row: usize, column: usize, cx: &mut App) -> Option<AnyElement> {
        let editing = self.state.read(cx).editing.as_ref()?;
        if (editing.row, editing.column) != (row, column) {
            return None;
        }
        let input = editing.input.clone();
        input.update(cx, |input, _| input.grouped = Some((space::SM, space::SM)));
        let finish = |step| {
            let table = self.clone();
            move |window: &mut Window, cx: &mut App| {
                table.finish(step, window, cx);
                cx.stop_propagation();
            }
        };
        let (enter, next, previous) = (
            finish(Step::Down),
            finish(Step::Next),
            finish(Step::Previous),
        );
        let colors = &cx.theme().colors;
        Some(
            div()
                .debug_selector(|| "ruxtui-cell-field".into())
                .absolute()
                .inset_0()
                .bg(colors.background)
                // Before the field, which has its own answer to Enter.
                .capture_action(move |_: &Submit, window, cx| enter(window, cx))
                .on_action(move |_: &FocusNext, window, cx| next(window, cx))
                .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
                .child(input)
                .child(focus::inner_ring(colors.ring).inset_0())
                .into_any_element(),
        )
    }
}
