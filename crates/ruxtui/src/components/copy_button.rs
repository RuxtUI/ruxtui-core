use std::time::Duration;

use gpui::{App, ClipboardItem, ElementId, IntoElement, RenderOnce, SharedString, Window};

use super::{Button, ButtonVariant, IconName};
use crate::tokens::ControlSize;

const FEEDBACK: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    /// Copies whose confirmation is still on screen.
    confirming: usize,
}

/// Button that copies a text and shows a check mark for a moment.
///
/// ```
/// # use ruxtui::CopyButton;
/// CopyButton::new("copy-command", "cargo add ruxtui");
/// ```
#[derive(IntoElement)]
pub struct CopyButton {
    id: ElementId,
    text: SharedString,
    size: ControlSize,
}

impl CopyButton {
    /// Creates a button that copies `text`. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            size: ControlSize::default(),
        }
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = (self.id.clone(), "copied");
        let state = window.use_keyed_state(key, cx, |_, _| State::default());
        let (label, icon) = if state.read(cx).confirming > 0 {
            ("Copied", IconName::Check)
        } else {
            ("Copy", IconName::Copy)
        };
        let text = self.text;
        Button::icon_only(self.id, label, icon)
            .variant(ButtonVariant::Ghost)
            .size(self.size)
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                state.update(cx, |state, cx| {
                    state.confirming += 1;
                    cx.notify();
                    cx.spawn(async move |state, cx| {
                        cx.background_executor().timer(FEEDBACK).await;
                        // Fails only if the button is no longer on screen.
                        let _ = state.update(cx, |state, cx| {
                            state.confirming -= 1;
                            cx.notify();
                        });
                    })
                    .detach();
                });
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    #[gpui::test]
    fn copies_by_mouse_and_keyboard(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            CopyButton::new("copy", "cargo add ruxtui").size(ControlSize::Sm)
        });
        assert_eq!(measure(cx), (28., 28.));
        let copied = |cx: &mut gpui::VisualTestContext| {
            let item = cx.read_from_clipboard();
            item.and_then(|item| item.text())
        };
        assert_eq!(copied(cx), None);
        click(cx, "subject");
        assert_eq!(copied(cx).as_deref(), Some("cargo add ruxtui"));

        cx.write_to_clipboard(ClipboardItem::new_string("other".into()));
        press(cx, "enter");
        assert_eq!(copied(cx).as_deref(), Some("cargo add ruxtui"));
        cx.executor().advance_clock(FEEDBACK);
        cx.run_until_parked();
    }
}
