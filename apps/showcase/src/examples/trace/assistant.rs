use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{IconName, Trace, TraceStatus, TraceStep};

pub struct Example {
    open: bool,
}

impl Default for Example {
    fn default() -> Self {
        Self { open: true }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(400.)).child(
            Trace::new("answer", "How the answer was made")
                .step(
                    TraceStep::new("search", "Searched the project")
                        .icon(IconName::Search)
                        .description("3 results")
                        .open(self.open)
                        .on_change(cx.listener(|this, open: &bool, _, cx| {
                            this.open = *open;
                            cx.notify();
                        }))
                        .children(
                            ["src/main.rs", "src/theme.rs", "README.md"]
                                .map(|file| div().py_0p5().child(file)),
                        ),
                )
                .step(
                    TraceStep::new("lint", "Ran the linter")
                        .icon(IconName::Terminal)
                        .description("2 errors")
                        .status(TraceStatus::Failed),
                )
                .step(TraceStep::new("edit", "Changing the theme").status(TraceStatus::Running))
                .step(TraceStep::new("check", "Check the result").status(TraceStatus::Pending)),
        )
    }
}
