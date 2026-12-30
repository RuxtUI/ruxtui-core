use std::{cmp::Ordering, collections::BTreeSet};

use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, DataTable, DataTableColumn, EmptyState, Input, InputChange, SortDirection,
};

const NAMES: [&str; 12] = [
    "Ana Souza",
    "Bruno Lima",
    "Carla Dias",
    "Daniel Reis",
    "Elisa Rocha",
    "Felipe Nunes",
    "Gabriela Melo",
    "Hugo Alves",
    "Irene Castro",
    "Jonas Prado",
    "Katia Moura",
    "Lucas Teles",
];
const TEAMS: [&str; 3] = ["Design", "Platform", "Support"];

pub struct Example {
    search: Entity<Input>,
    sort: (usize, SortDirection),
    /// Positions in `NAMES`, which stay the same when the order changes.
    selected: BTreeSet<usize>,
    widths: [Option<gpui::Pixels>; 3],
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Input::new("Filter people", cx).placeholder("Filter people"));
        let subscription = cx.subscribe(&search, |_, _, event, cx| {
            if let InputChange::Change(_) = event {
                cx.notify();
            }
        });
        Self {
            search,
            sort: (0, SortDirection::Ascending),
            selected: BTreeSet::new(),
            widths: [None, None, Some(px(120.))],
            _subscription: subscription,
        }
    }

    /// The people that match the filter, in the order of the sort.
    fn visible(&self, cx: &Context<Self>) -> Vec<usize> {
        let query = self.search.read(cx).value().to_lowercase();
        let mut people: Vec<_> = (0..NAMES.len())
            .filter(|person| NAMES[*person].to_lowercase().contains(&query))
            .collect();
        let (column, direction) = self.sort;
        people.sort_by(|a, b| {
            let order = match column {
                0 => NAMES[*a].cmp(NAMES[*b]),
                1 => team(*a).cmp(team(*b)),
                _ => tickets(*a).cmp(&tickets(*b)),
            };
            match direction {
                SortDirection::Ascending => order,
                SortDirection::Descending => Ordering::reverse(order),
            }
        });
        people
    }
}

fn team(person: usize) -> &'static str {
    TEAMS[person % TEAMS.len()]
}

fn tickets(person: usize) -> usize {
    (person * 37 + 11) % 90
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visible = self.visible(cx);
        let rows: Vec<_> = (0..visible.len())
            .filter(|row| self.selected.contains(&visible[*row]))
            .collect();
        let cells = visible.clone();
        let count = visible.len();

        let columns = [
            DataTableColumn::new("Name").min_width(px(140.)),
            DataTableColumn::new("Team").min_width(px(100.)),
            DataTableColumn::new("Tickets").align_end(),
        ];
        let mut table = DataTable::new("people", "People", count, move |row, column, _, _| {
            let person = cells[row];
            match column {
                0 => NAMES[person].to_string(),
                1 => team(person).to_string(),
                _ => tickets(person).to_string(),
            }
        });
        for (mut column, width) in columns.into_iter().zip(self.widths) {
            if let Some(width) = width {
                column = column.width(width);
            }
            table = table.column(column.sortable());
        }

        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        let muted = theme.colors.muted_foreground;
        div()
            .w_full()
            .max_w(px(640.))
            .flex()
            .flex_col()
            .gap_2()
            .child(self.search.clone())
            .child(
                table
                    .sort(Some(self.sort))
                    .on_sort(cx.listener(|this, sort, _, cx| {
                        this.sort = *sort;
                        cx.notify();
                    }))
                    .multiple(true)
                    .selected(rows)
                    .on_selection_change(cx.listener(move |this, rows: &BTreeSet<usize>, _, cx| {
                        // People hidden by the filter stay selected.
                        this.selected.retain(|person| !visible.contains(person));
                        this.selected.extend(rows.iter().map(|row| visible[*row]));
                        cx.notify();
                    }))
                    .on_resize(cx.listener(|this, (column, width): &(usize, _), _, cx| {
                        this.widths[*column] = Some(*width);
                        cx.notify();
                    }))
                    .empty(EmptyState::new("No people found"))
                    .h(px(264.))
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
            .child(
                div()
                    .text_color(muted)
                    .child(format!("{} selected", self.selected.len())),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_selection_survives_sorting_and_filtering(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        let selected = |cx: &mut gpui::VisualTestContext| {
            example.read_with(cx, |example, _| example.selected.clone())
        };
        // The filter, then the table: select the first row and reverse the sort.
        cx.simulate_keystrokes("tab tab space");
        assert_eq!(selected(cx), BTreeSet::from([0]));
        cx.simulate_keystrokes("up right enter");
        cx.simulate_keystrokes("shift-tab");
        cx.simulate_input("bru");
        cx.simulate_keystrokes("tab secondary-a");
        assert_eq!(selected(cx), BTreeSet::from([0, 1]));
        cx.simulate_keystrokes("shift-tab");
        cx.simulate_input("zzz");
        assert_eq!(
            example.update(cx, |example, cx| example.visible(cx).len()),
            0
        );
        assert_eq!(selected(cx), BTreeSet::from([0, 1]));
    }
}
