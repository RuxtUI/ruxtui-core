use std::path::PathBuf;

use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{FileField, IconName};

#[derive(Default)]
pub struct Example {
    photos: Vec<PathBuf>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).child(
            FileField::new("photos", "Photos")
                .multiple(true)
                .icon(IconName::Image)
                .placeholder("Choose photos or drop them here")
                .value(&self.photos)
                .on_change(cx.listener(|this, paths: &[PathBuf], _, cx| {
                    this.photos = paths.to_vec();
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn keeps_the_chosen_photos(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        crate::testing::activate(cx, 1);
        cx.simulate_path_prompt_response(|_| Some(vec!["one.png".into(), "two.png".into()]));
        cx.run_until_parked();
        assert_eq!(example.read_with(cx, |example, _| example.photos.len()), 2);
    }
}
