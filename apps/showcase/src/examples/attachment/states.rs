use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Attachment, AttachmentState, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .max_w(px(320.))
            .child(
                Attachment::new("done", "quarterly-report.pdf")
                    .icon(IconName::FileText)
                    .description("PDF, 2.4 MB"),
            )
            .child(
                Attachment::new("loading", "interview.mp3")
                    .description("Sending, 64%")
                    .state(AttachmentState::Loading),
            )
            .child(
                Attachment::new("failed", "backup.zip")
                    .description("Larger than 10 MB")
                    .state(AttachmentState::Failed),
            )
    }
}
