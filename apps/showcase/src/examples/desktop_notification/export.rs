use gpui::{App, Context, IntoElement, Render, WeakEntity, Window, div, prelude::*};
use ruxtui::{ActiveTheme, Button, DesktopNotification, LiveRegion};

pub struct Example {
    answer: &'static str,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            answer: "Click the notification to see the answer here.",
        }
    }
}

impl Example {
    fn notify(&mut self, cx: &mut Context<Self>) {
        let (clicked, later) = (cx.weak_entity(), cx.weak_entity());
        let answer = |example: WeakEntity<Self>, answer| {
            move |cx: &mut App| {
                // Only fails if this page is no longer open.
                let _ = example.update(cx, |example, cx| {
                    example.answer = answer;
                    cx.notify();
                });
                cx.activate(true);
            }
        };
        DesktopNotification::new("export", "Export finished")
            .body("24 photos are ready.")
            .on_click(answer(clicked, "You clicked the notification."))
            .action("Remind me later", answer(later, "You asked for later."))
            .show(cx);
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(
                Button::new("notify", "Send a notification")
                    .on_click(cx.listener(|this, _, _, cx| this.notify(cx))),
            )
            .child(
                div()
                    .text_color(cx.theme().colors.muted_foreground)
                    .child(LiveRegion::new("answer", self.answer)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{SystemNotificationResponse, TestAppContext};

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn shows_what_the_user_answered(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_app_identity("com.example.photos", "Photos"));
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        cx.simulate_system_notification_response(SystemNotificationResponse {
            tag: "export".into(),
            action_id: None,
        });
        let answer = example.read_with(cx, |example, _| example.answer);
        assert_eq!(answer, "You clicked the notification.");
    }
}
