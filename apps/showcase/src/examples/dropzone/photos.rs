use std::path::PathBuf;

use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Attachment, Dropzone};

#[derive(Default)]
pub struct Example {
    files: Vec<PathBuf>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.iter().enumerate().map(|(index, path)| {
            let name = path.file_name().unwrap_or(path.as_os_str());
            Attachment::new(("file", index), name.to_string_lossy().into_owned()).on_remove(
                cx.listener(move |this, _, _, cx| {
                    this.files.remove(index);
                    cx.notify();
                }),
            )
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(380.))
            .child(
                Dropzone::new("photos", "Drop files here or click to choose")
                    .description("Any file, as many as you want")
                    .multiple(true)
                    .on_choose(cx.listener(|this, paths: &[PathBuf], _, cx| {
                        this.files.extend_from_slice(paths);
                        cx.notify();
                    })),
            )
            .children(files)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn adds_and_removes_files(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        cx.simulate_path_prompt_response(|_| Some(vec!["one.png".into(), "two.png".into()]));
        cx.run_until_parked();
        activate(cx, 1);
        let files = example.read_with(cx, |example, _| example.files.clone());
        assert_eq!(files, [PathBuf::from("two.png")]);
    }
}
