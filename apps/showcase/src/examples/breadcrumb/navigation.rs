use gpui::{Context, IntoElement, Render, Window};
use ruxtui::Breadcrumb;

const PATH: [&str; 4] = ["Projects", "Website", "Settings", "Members"];

pub struct Example {
    level: usize,
}

impl Default for Example {
    fn default() -> Self {
        Self { level: PATH.len() }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Breadcrumb::new("path", "Path")
            .items(PATH.into_iter().take(self.level))
            .on_open(cx.listener(|this, index: &usize, _, cx| {
                this.level = index + 1;
                cx.notify();
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_a_level(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 2);
        assert_eq!(example.read_with(cx, |example, _| example.level), 2);
    }
}
