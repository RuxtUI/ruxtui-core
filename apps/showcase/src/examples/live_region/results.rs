use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{ActiveTheme, Input, InputChange, LiveRegion};

const FRUITS: [&str; 5] = ["Apple", "Banana", "Blueberry", "Cherry", "Grape"];

pub struct Example {
    search: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Input::new("Search fruits", cx).placeholder("Search fruits"));
        cx.subscribe(&search, |_, _, _: &InputChange, cx| cx.notify())
            .detach();
        Self { search }
    }

    fn summary(&self, cx: &mut Context<Self>) -> String {
        let search = self.search.read(cx).value().to_lowercase();
        let found = FRUITS
            .iter()
            .filter(|fruit| fruit.to_lowercase().contains(&search))
            .count();
        match found {
            1 => "1 fruit".into(),
            _ => format!("{found} fruits"),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_64()
            .child(self.search.clone())
            .child(
                LiveRegion::new("found", self.summary(cx))
                    .text_color(cx.theme().colors.muted_foreground),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn counts_what_the_search_finds(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        let mut summary = |keys: &str| {
            cx.simulate_keystrokes(keys);
            example.update(cx, |example, cx| example.summary(cx))
        };
        assert_eq!(summary("tab"), "5 fruits");
        assert_eq!(summary("b"), "2 fruits");
        assert_eq!(summary("a"), "1 fruit");
    }
}
