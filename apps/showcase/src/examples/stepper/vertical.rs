use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Step, Stepper};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(320.)).child(
            Stepper::new("release", "Release")
                .steps([
                    Step::new("Build").description("Finished in 2 minutes"),
                    Step::new("Sign")
                        .description("The certificate expired")
                        .invalid(true),
                    Step::new("Publish").description("Waits for the signature"),
                ])
                .current(1)
                .vertical(true),
        )
    }
}
