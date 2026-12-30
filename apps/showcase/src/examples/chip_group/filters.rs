use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, Chip, ChipGroup, IconName, tokens::ControlSize};

pub struct Example {
    filters: Vec<Chip>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            filters: vec![
                Chip::new("Open").icon(IconName::CircleDot),
                Chip::new("Ana Souza").icon(IconName::User),
                Chip::new("This week").icon(IconName::Calendar),
                Chip::new("Bug").icon(IconName::Tag),
            ],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                ChipGroup::new("filters", "Filters")
                    .chips(self.filters.clone())
                    .on_remove(cx.listener(|this, index: &usize, _, cx| {
                        this.filters.remove(*index);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("reset", "Reset")
                    .size(ControlSize::Sm)
                    .on_click(cx.listener(|this, _, _, cx| {
                        *this = Self::default();
                        cx.notify();
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn filters_can_be_removed_and_put_back(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert_eq!(example.read_with(cx, |example, _| example.filters.len()), 3);
        activate(cx, 1);
        assert_eq!(example.read_with(cx, |example, _| example.filters.len()), 4);
    }
}
