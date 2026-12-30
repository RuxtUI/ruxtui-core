use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    Button, ButtonVariant, DocumentTab, DocumentTabMove, DocumentTabs, IconName,
    tokens::ControlSize,
};

struct Document {
    id: usize,
    title: String,
    unsaved: bool,
    pinned: bool,
}

pub struct Example {
    documents: Vec<Document>,
    /// The id, which stays the same when the tabs move.
    active: usize,
    next_id: usize,
}

impl Default for Example {
    fn default() -> Self {
        let documents = [
            ("README.md", false, true),
            ("main.rs", true, false),
            ("theme.rs", false, false),
        ];
        Self {
            next_id: documents.len(),
            documents: documents
                .into_iter()
                .enumerate()
                .map(|(id, (title, unsaved, pinned))| Document {
                    id,
                    title: title.into(),
                    unsaved,
                    pinned,
                })
                .collect(),
            active: 1,
        }
    }
}

impl Example {
    fn add(&mut self, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.documents.push(Document {
            id,
            title: format!("untitled-{id}.rs"),
            unsaved: false,
            pinned: false,
        });
        self.active = id;
        self.next_id += 1;
        cx.notify();
    }

    fn close(&mut self, index: usize, cx: &mut Context<Self>) {
        let closed = self.documents.remove(index);
        let neighbor = self.documents.get(index).or(self.documents.last());
        if let Some(neighbor) = neighbor
            && closed.id == self.active
        {
            self.active = neighbor.id;
        }
        cx.notify();
    }

    fn reorder(&mut self, change: DocumentTabMove, cx: &mut Context<Self>) {
        let document = self.documents.remove(change.from);
        self.documents.insert(change.to, document);
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.documents.iter().position(|d| d.id == self.active);
        let tabs = self.documents.iter().map(|document| {
            DocumentTab::new(document.id, document.title.clone())
                .icon(IconName::FileText)
                .unsaved(document.unsaved)
                .pinned(document.pinned)
        });
        div().w_full().max_w(px(560.)).child(
            DocumentTabs::new("files", "Open files")
                .tabs(tabs)
                .selected(active)
                .on_change(cx.listener(|this, index: &usize, _, cx| {
                    this.active = this.documents[*index].id;
                    cx.notify();
                }))
                .on_close(cx.listener(|this, index: &usize, _, cx| this.close(*index, cx)))
                .on_reorder(cx.listener(|this, change, _, cx| this.reorder(*change, cx)))
                .trailing(
                    Button::icon_only("new", "New file", IconName::Plus)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .on_click(cx.listener(|this, _, _, cx| this.add(cx))),
                )
                .when_some(active, |this, index| {
                    let title = self.documents[index].title.clone();
                    this.child(div().p(px(12.)).child(format!("Contents of {title}")))
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    fn titles(example: &Example) -> Vec<&str> {
        example.documents.iter().map(|d| d.title.as_str()).collect()
    }

    #[gpui::test]
    fn documents_move_close_and_open(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab ctrl-shift-pagedown");
        example.read_with(cx, |example, _| {
            assert_eq!(titles(example), ["README.md", "theme.rs", "main.rs"]);
        });
        cx.simulate_keystrokes("delete");
        example.read_with(cx, |example, _| {
            assert_eq!(titles(example), ["README.md", "theme.rs"]);
            assert_eq!(example.active, 2);
        });
        cx.simulate_keystrokes("left");
        activate(cx, 1);
        example.read_with(cx, |example, _| {
            assert_eq!(titles(example), ["README.md", "theme.rs", "untitled-3.rs"]);
            assert_eq!(example.active, 3);
        });
    }
}
