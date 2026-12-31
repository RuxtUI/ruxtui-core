use std::path::PathBuf;

use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Field, FileField};

pub struct Example {
    folder: Vec<PathBuf>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            folder: vec!["C:/Users/Ana/Documents/Projects/Harbor/exports/final".into()],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).child(
            Field::new("export-field", "Export folder")
                .description("New images are saved here.")
                .child(
                    FileField::new("export", "Export folder")
                        .folder(true)
                        .placeholder("Choose a folder")
                        .value(&self.folder)
                        .on_change(cx.listener(|this, paths: &[PathBuf], _, cx| {
                            this.folder = paths.to_vec();
                            cx.notify();
                        })),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn clears_the_folder(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab delete");
        assert!(example.read_with(cx, |example, _| example.folder.is_empty()));
    }
}
