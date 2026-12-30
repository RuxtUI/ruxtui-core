use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*};
use ruxtui::{
    EmptyState, IconName, Input, InputChange, InputGroup, Table, TableColumn, Toggle, ToggleGroup,
    ToggleVariant,
};

const KINDS: [&str; 4] = ["All", "Code", "Images", "Documents"];

const FILES: [(&str, &str, &str); 7] = [
    ("main.rs", "Code", "4 KB"),
    ("theme.rs", "Code", "9 KB"),
    ("Cargo.toml", "Code", "1 KB"),
    ("icon.svg", "Images", "2 KB"),
    ("screenshot.png", "Images", "840 KB"),
    ("roadmap.md", "Documents", "6 KB"),
    ("license.txt", "Documents", "1 KB"),
];

/// Search and filters over a table, with a message for when nothing matches.
pub struct Files {
    search: Entity<Input>,
    query: String,
    kind: usize,
    _subscription: Subscription,
}

impl Files {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Input::new("Search files", cx).placeholder("Search files"));
        let subscription = cx.subscribe(&search, |this, _, event, cx| {
            if let InputChange::Change(value) = event {
                this.query = value.to_lowercase();
                cx.notify();
            }
        });
        Self {
            search,
            query: String::new(),
            kind: 0,
            _subscription: subscription,
        }
    }

    fn matches(&self, name: &str, kind: &str) -> bool {
        (self.kind == 0 || KINDS[self.kind] == kind) && name.to_lowercase().contains(&self.query)
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = KINDS.into_iter().enumerate().map(|(index, kind)| {
            Toggle::new(kind, kind)
                .pressed(self.kind == index)
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.kind = index;
                    cx.notify();
                }))
        });
        let found: Vec<_> = FILES
            .into_iter()
            .filter(|(name, kind, _)| self.matches(name, kind))
            .collect();
        let results = if found.is_empty() {
            EmptyState::new("No files found")
                .description("Try another name or another kind.")
                .icon(IconName::Search)
                .into_any_element()
        } else {
            found
                .into_iter()
                .fold(
                    Table::new("files", "Files")
                        .column("Name")
                        .column("Kind")
                        .column(TableColumn::new("Size").align_end()),
                    |table, (name, kind, size)| table.row([name, kind, size]),
                )
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(InputGroup::new(self.search.clone()).leading(IconName::Search)),
                    )
                    .child(
                        ToggleGroup::new("kind", "Kind")
                            .variant(ToggleVariant::Outline)
                            .items(kinds),
                    ),
            )
            .child(results)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    fn found(files: &Files) -> Vec<&str> {
        let matches = |(name, kind, _): &(&'static str, &str, &str)| files.matches(name, kind);
        FILES
            .iter()
            .filter(|file| matches(file))
            .map(|(name, ..)| *name)
            .collect()
    }

    #[gpui::test]
    fn search_and_kind_narrow_the_list(cx: &mut TestAppContext) {
        let (files, cx) = open(cx, Files::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("ICON");
        files.read_with(cx, |files, _| assert_eq!(found(files), ["icon.svg"]));

        activate(cx, 1);
        cx.simulate_keystrokes("right");
        activate(cx, 0);
        files.read_with(cx, |files, _| assert_eq!(files.kind, 1));
        files.read_with(cx, |files, _| assert!(found(files).is_empty()));
    }
}
