use std::ops::Range;

use gpui::{
    Context, Entity, HighlightStyle, IntoElement, Render, StyledText, Subscription, Window, div,
    prelude::*, px,
};
use ruxtui::{ActiveTheme, FindBar, FindDirection, Input, InputChange, find_matches};

const TEXT: &str = "The harbor opens at six. Boats that arrive before the harbor opens \
    wait outside, with their lights on. The Harbor Master calls them one by one.";

pub struct Example {
    query: Entity<Input>,
    results: Vec<Range<usize>>,
    current: usize,
    match_case: bool,
    _query_changes: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| Input::new("Find", cx).default_value("harbor"));
        let query_changes = cx.subscribe(&query, |this, _, event, cx| {
            if matches!(event, InputChange::Change(_)) {
                this.search(cx);
            }
        });
        let mut example = Self {
            query,
            results: Vec::new(),
            current: 0,
            match_case: false,
            _query_changes: query_changes,
        };
        example.search(cx);
        example
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        self.results = find_matches(TEXT, self.query.read(cx).value(), self.match_case);
        self.current = 0;
        cx.notify();
    }

    fn go(&mut self, direction: &FindDirection, cx: &mut Context<Self>) {
        if let Some(next) = direction.step(self.current, self.results.len()) {
            self.current = next;
            cx.notify();
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let highlights = self.results.iter().enumerate().map(|(index, range)| {
            let is_current = index == self.current;
            let style = HighlightStyle {
                color: is_current.then_some(colors.background),
                background_color: Some(if is_current {
                    colors.warning
                } else {
                    colors.warning.opacity(0.3)
                }),
                ..Default::default()
            };
            (range.clone(), style)
        });
        let text = StyledText::new(TEXT).with_highlights(highlights);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(420.))
            .child(
                FindBar::new("find", self.query.clone())
                    .w_full()
                    .results(Some(self.current), self.results.len())
                    .match_case(
                        self.match_case,
                        cx.listener(|this, match_case: &bool, _, cx| {
                            this.match_case = *match_case;
                            this.search(cx);
                        }),
                    )
                    .on_move(cx.listener(|this, direction: &FindDirection, _, cx| {
                        this.go(direction, cx);
                    })),
            )
            .child(text)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn goes_through_the_results(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab enter enter");
        assert_eq!(example.read_with(cx, |example, _| example.current), 2);
        activate(cx, 1);
        let results = example.read_with(cx, |example, _| example.results.len());
        assert_eq!(results, 2, "one has a capital letter");
    }
}
