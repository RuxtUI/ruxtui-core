use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Select;

const REGIONS: [&str; 5] = ["Frankfurt", "Mumbai", "São Paulo", "Sydney", "Virginia"];

#[derive(Default)]
pub struct Example {
    region: Option<usize>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(
            Select::new("region", "Region")
                .placeholder("Choose a region")
                .options(REGIONS)
                .selected(self.region)
                .on_change(cx.listener(|this, index: &usize, _, cx| {
                    this.region = Some(*index);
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
    fn chooses_a_region(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab down down enter");
        assert_eq!(example.read_with(cx, |example, _| example.region), Some(1));
    }
}
