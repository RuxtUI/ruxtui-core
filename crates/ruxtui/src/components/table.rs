use gpui::{
    AnyElement, App, Div, ElementId, IntoElement, Length, ParentElement, RenderOnce, Role,
    SharedString, Styled, Window, div, prelude::*, rems,
};

use super::selection;
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Column of a [`Table`]. A string makes one that shares the free width.
pub struct TableColumn {
    title: SharedString,
    width: Option<Length>,
    align_end: bool,
}

impl TableColumn {
    /// Creates a column.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            width: None,
            align_end: false,
        }
    }

    /// Sets a fixed width. The other columns share what is left.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Aligns the content to the right, for numbers.
    pub fn align_end(mut self) -> Self {
        self.align_end = true;
        self
    }

    fn cell(&self) -> Div {
        div()
            .flex()
            .items_center()
            .min_w_0()
            .p(space::SM)
            .when(self.align_end, |this| this.justify_end())
            .map(|this| match self.width {
                Some(width) => this.flex_none().w(width),
                None => this.flex_1(),
            })
    }
}

impl<T: Into<SharedString>> From<T> for TableColumn {
    fn from(title: T) -> Self {
        Self::new(title)
    }
}

/// Cell of a [`Table`]. A string makes a text cell.
pub struct TableCell {
    pub(super) text: Option<SharedString>,
    pub(super) content: AnyElement,
}

impl TableCell {
    /// Creates a cell with any element, for example a [`Badge`](super::Badge).
    pub fn element(content: impl IntoElement) -> Self {
        Self {
            text: None,
            content: content.into_any_element(),
        }
    }

    /// Name that screen readers announce for the cell. A text cell already has one.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.text = Some(label.into());
        self
    }
}

impl<T: Into<SharedString>> From<T> for TableCell {
    fn from(text: T) -> Self {
        let text = text.into();
        Self {
            text: Some(text.clone()),
            content: div()
                .truncate()
                .child(selection::text(text))
                .into_any_element(),
        }
    }
}

/// Rows of data under named columns.
///
/// It draws every row, so it suits short lists.
///
/// ```
/// # use ruxtui::{Table, TableColumn};
/// Table::new("invoices", "Invoices")
///     .column("Client")
///     .column(TableColumn::new("Amount").align_end())
///     .row(["Acme", "$250.00"])
///     .row(["Globex", "$120.00"]);
/// ```
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    label: SharedString,
    columns: Vec<TableColumn>,
    rows: Vec<Vec<TableCell>>,
}

impl Table {
    /// Creates an empty table. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            columns: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Adds a column.
    pub fn column(mut self, column: impl Into<TableColumn>) -> Self {
        self.columns.push(column.into());
        self
    }

    /// Adds a row, with one cell for each column. Cells after the last column do not
    /// show.
    pub fn row(mut self, cells: impl IntoIterator<Item = impl Into<TableCell>>) -> Self {
        self.rows.push(cells.into_iter().map(Into::into).collect());
        self
    }
}

impl RenderOnce for Table {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let hover = colors.muted.opacity(0.5);
        let last = self.rows.len().saturating_sub(1);
        let columns = &self.columns;

        let header = div()
            .id("header")
            .role(Role::Row)
            .flex()
            .h(rems(2.5))
            .border_b_1()
            .border_color(colors.border)
            .font_weight(weight::MEDIUM)
            .whitespace_nowrap()
            .children(columns.iter().enumerate().map(|(index, column)| {
                column
                    .cell()
                    .id(index)
                    .role(Role::ColumnHeader)
                    .aria_label(column.title.clone())
                    .child(div().truncate().child(column.title.clone()))
            }));
        let rows =
            self.rows.into_iter().enumerate().map(|(index, cells)| {
                div()
                    .id(index)
                    .role(Role::Row)
                    .aria_row_index(index + 1)
                    .flex()
                    .when(index < last, |this| {
                        this.border_b_1().border_color(colors.border)
                    })
                    .hover(move |style| style.bg(hover))
                    .children(columns.iter().zip(cells).enumerate().map(
                        |(index, (column, cell))| {
                            column
                                .cell()
                                .id(index)
                                .role(Role::Cell)
                                .when_some(cell.text, |this, text| this.aria_label(text))
                                .child(cell.content)
                        },
                    ))
            });

        div()
            .id(self.id)
            .role(Role::Table)
            .aria_label(self.label)
            .aria_column_count(columns.len())
            .flex()
            .flex_col()
            .w_full()
            .text_token(text::BASE)
            .child(header)
            .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure, size_of};

    #[gpui::test]
    fn free_columns_share_what_fixed_ones_leave(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            let wide = |name: &'static str| {
                TableCell::element(
                    div()
                        .w_full()
                        .h(px(20.))
                        .debug_selector(move || name.into()),
                )
            };
            div().w(px(500.)).child(
                Table::new("invoices", "Invoices")
                    .column("Client")
                    .column("Email")
                    .column(TableColumn::new("Amount").width(px(100.)).align_end())
                    .row([wide("client"), "ana@example.com".into(), wide("amount")])
                    .row(["Globex", "bo@example.com", "$120.00"]),
            )
        });
        assert_eq!(measure(cx), (500., 40. + (36. + 1.) + 36.));
        assert_eq!(size_of(cx, "client").0, 200. - 16.);
        assert_eq!(size_of(cx, "amount").0, 100. - 16.);
    }

    #[gpui::test]
    fn a_cell_with_an_element_can_be_named(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            Table::new("jobs", "Jobs")
                .column("State")
                .row([TableCell::element(div()).label("Build passed")])
        });
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx.update(|window, _| window.debug_a11y_tree_json());
        assert!(tree.is_some_and(|tree| tree.contains("\"Build passed\"")));
    }
}
