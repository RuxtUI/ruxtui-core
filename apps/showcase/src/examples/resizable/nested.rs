use gpui::{Axis, Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Resizable, ResizablePanel, tokens::space};

pub struct Example {
    columns: Vec<f32>,
    rows: Vec<f32>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            columns: vec![40., 60.],
            rows: vec![65., 35.],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = |name: &'static str| {
            ResizablePanel::new(name)
                .min(20.)
                .child(div().p(space::LG).child(name))
        };
        let rows = Resizable::new("rows", "Editor and terminal")
            .axis(Axis::Vertical)
            .panels([panel("Editor"), panel("Terminal")])
            .sizes(self.rows.clone())
            .on_change(cx.listener(|this, sizes: &[f32], _, cx| {
                this.rows = sizes.to_vec();
                cx.notify();
            }));
        Resizable::new("columns", "Files and editor")
            .h(px(240.))
            .max_w(px(480.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .rounded(cx.theme().radius)
            .panels([
                panel("Files"),
                ResizablePanel::new("Work area").min(30.).child(rows),
            ])
            .sizes(self.columns.clone())
            .on_change(cx.listener(|this, sizes: &[f32], _, cx| {
                this.columns = sizes.to_vec();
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
    fn each_group_keeps_its_own_sizes(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right tab up");
        example.read_with(cx, |example, _| {
            assert_eq!(example.columns, [45., 55.]);
            assert_eq!(example.rows, [60., 40.]);
        });
    }
}
