use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Resizable, ResizablePanel, tokens::space};

pub struct Example {
    sizes: Vec<f32>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            sizes: vec![30., 70.],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = |text: String| div().p(space::LG).child(text);
        let [files, editor] = [self.sizes[0], self.sizes[1]].map(|size| format!("{size:.0}%"));
        Resizable::new("workspace", "Workspace")
            .h(px(200.))
            .max_w(px(480.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .rounded(cx.theme().radius)
            .grips(true)
            .panels([
                ResizablePanel::new("Files")
                    .min(20.)
                    .max(50.)
                    .collapsible(true)
                    .child(text(format!("Files: {files}"))),
                ResizablePanel::new("Editor").child(text(format!("Editor: {editor}"))),
            ])
            .sizes(self.sizes.clone())
            .on_change(cx.listener(|this, sizes: &[f32], _, cx| {
                this.sizes = sizes.to_vec();
                cx.notify();
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_handle_resizes_and_collapses_the_files(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right");
        assert_eq!(
            example.read_with(cx, |example, _| example.sizes.clone()),
            [35., 65.]
        );
        cx.simulate_keystrokes("enter");
        assert_eq!(
            example.read_with(cx, |example, _| example.sizes.clone()),
            [0., 100.]
        );
    }
}
