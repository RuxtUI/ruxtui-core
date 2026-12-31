use gpui::{
    App, CursorStyle, Div, Entity, Focusable, IntoElement, MouseButton, ParentElement, RenderOnce,
    Role, SharedString, Styled, Window, div, prelude::*,
};

use super::{
    Attachment, AttachmentState, Button, IconName, InputChange, InputGroupAddon, Textarea, focus,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

type StopHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Field for a message to a person or to an assistant, with the files that go with it and
/// a button to send.
///
/// Enter sends and Shift+Enter starts a new line. Both Enter and the button make the
/// [`Textarea`] emit [`InputChange::Submit`], so subscribe to it once. An empty message
/// is not sent, nor is one with a file that is still on its way.
///
/// The [`Textarea`] brings the size and the invalid and disabled states. Give it
/// `max_rows`, or it grows without end.
///
/// ```
/// # use gpui::Entity;
/// # use ruxtui::{Attachment, PromptInput, Textarea};
/// # fn example(message: Entity<Textarea>) {
/// PromptInput::new(message)
///     .attachment(Attachment::new("report", "report.pdf"))
///     .running(true)
///     .on_stop(|_window, _cx| { /* ... */ });
/// # }
/// ```
#[derive(IntoElement)]
pub struct PromptInput {
    textarea: Entity<Textarea>,
    attachments: Vec<Attachment>,
    leading: Vec<InputGroupAddon>,
    trailing: Vec<InputGroupAddon>,
    running: bool,
    send_label: SharedString,
    stop_label: SharedString,
    on_stop: Option<StopHandler>,
}

impl PromptInput {
    /// Puts a field in the group. Create the textarea once and keep its [`Entity`].
    pub fn new(textarea: Entity<Textarea>) -> Self {
        Self {
            textarea,
            attachments: Vec::new(),
            leading: Vec::new(),
            trailing: Vec::new(),
            running: false,
            send_label: "Send".into(),
            stop_label: "Stop".into(),
            on_stop: None,
        }
    }

    /// Adds a file above the text.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Adds several files above the text.
    pub fn attachments(mut self, attachments: impl IntoIterator<Item = Attachment>) -> Self {
        self.attachments.extend(attachments);
        self
    }

    /// Adds a control under the text, at the start.
    pub fn leading(mut self, addon: impl Into<InputGroupAddon>) -> Self {
        self.leading.push(addon.into());
        self
    }

    /// Adds a control under the text, before the button that sends.
    pub fn trailing(mut self, addon: impl Into<InputGroupAddon>) -> Self {
        self.trailing.push(addon.into());
        self
    }

    /// Whether the answer is on its way. Nothing is sent meanwhile, but the user can
    /// write.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Changes the names of the button that sends and stops, for other languages.
    pub fn labels(mut self, send: impl Into<SharedString>, stop: impl Into<SharedString>) -> Self {
        self.send_label = send.into();
        self.stop_label = stop.into();
        self
    }

    /// While [`running`](Self::running), a button that stops takes the place of the one
    /// that sends.
    pub fn on_stop(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for PromptInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let textarea = self.textarea.read(cx);
        let (label, disabled, invalid) =
            (textarea.label.clone(), textarea.disabled, textarea.invalid);
        let has_content = !textarea.value().trim().is_empty() || !self.attachments.is_empty();
        let sending_files = self
            .attachments
            .iter()
            .any(|file| file.state == AttachmentState::Loading);
        let can_send = has_content && !sending_files && !self.running && !disabled;
        self.textarea
            .update(cx, |textarea, _| textarea.prompt = Some(can_send));

        let focus = self.textarea.focus_handle(cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius_xl();
        let (border, ring) = if invalid {
            let alpha = if theme.is_dark() { 0.4 } else { 0.2 };
            (colors.destructive, Some(colors.destructive.opacity(alpha)))
        } else if !disabled && focus.is_focused(window) {
            (colors.ring, Some(colors.ring.opacity(0.5)))
        } else {
            (colors.input, None)
        };
        let fill = if disabled {
            colors.input.opacity(0.5)
        } else {
            theme.control_fill()
        };

        let send = match self.on_stop.filter(|_| self.running) {
            Some(on_stop) => Button::icon_only("stop", self.stop_label, IconName::Square)
                .on_click(move |_, window, cx| on_stop(window, cx)),
            None => {
                let textarea = self.textarea.clone();
                Button::icon_only("send", self.send_label, IconName::ArrowUp)
                    .disabled(!can_send)
                    .on_click(move |_, window, cx| {
                        // The button is about to be disabled, and would lose the focus.
                        window.focus(&textarea.focus_handle(cx), cx);
                        textarea.update(cx, |_, cx| cx.emit(InputChange::Submit));
                    })
            }
        }
        .size(ControlSize::Sm);
        let group = |id: &'static str, addons: Vec<InputGroupAddon>, cx: &App| -> Div {
            div()
                .flex()
                .items_center()
                .gap(space::XS)
                .text_color(cx.theme().colors.muted_foreground)
                .children(addons.into_iter().enumerate().map(|(index, addon)| {
                    div()
                        .id((id, index))
                        .child(addon.render(index, ControlSize::Md, cx))
                }))
        };

        div()
            .id(("ruxtui-prompt-input", self.textarea.entity_id()))
            .role(Role::Group)
            .aria_label(label)
            .flex()
            .flex_col()
            .w_full()
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(fill)
            .when_some(ring, |this, color| this.child(focus::ring(color, radius)))
            .map(|this| {
                if disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                this.cursor(CursorStyle::IBeam).on_mouse_down(
                    MouseButton::Left,
                    move |_, window, cx| {
                        // The text or another control has already taken the click.
                        if !window.default_prevented() {
                            window.focus(&focus, cx);
                            window.prevent_default();
                            window.request_virtual_keyboard();
                        }
                    },
                )
            })
            .when(!self.attachments.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::SM)
                        .p(space::SM)
                        .pb_0()
                        .children(self.attachments),
                )
            })
            .child(self.textarea)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(space::SM)
                    .p(space::SM)
                    .pt_0()
                    .child(group("leading", self.leading, cx))
                    .child(
                        group("trailing", self.trailing, cx).child(
                            div()
                                .debug_selector(|| "ruxtui-prompt-input-send".into())
                                // A click on a disabled button must not focus the field.
                                .on_mouse_down(MouseButton::Left, |_, window, _| {
                                    window.prevent_default();
                                })
                                .child(send),
                        ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::components::testing::{click, draw, press};

    const SEND: &str = "ruxtui-prompt-input-send";

    /// Draws the field and counts what it sends.
    fn open(
        cx: &mut TestAppContext,
        change: fn(PromptInput) -> PromptInput,
    ) -> (Entity<Textarea>, Rc<Cell<u32>>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let textarea = cx.new(|cx| Textarea::new("Message", cx).max_rows(4));
        let sent = Rc::new(Cell::new(0));
        let count = sent.clone();
        cx.update(|cx| {
            cx.subscribe(&textarea, move |_, event, _| {
                if matches!(event, InputChange::Submit) {
                    count.set(count.get() + 1);
                }
            })
            .detach();
        });
        let field = textarea.clone();
        let cx = draw(cx, move || {
            div()
                .w(px(400.))
                .child(change(PromptInput::new(field.clone())))
        });
        cx.update(|window, cx| window.focus(&textarea.focus_handle(cx), cx));
        cx.run_until_parked();
        (textarea, sent, cx)
    }

    #[gpui::test]
    fn enter_and_the_button_send(cx: &mut TestAppContext) {
        let (textarea, sent, cx) = open(cx, |prompt| prompt);
        press(cx, "enter");
        click(cx, SEND);
        assert_eq!(sent.get(), 0, "there is nothing to send");

        press(cx, "a shift-enter b enter");
        assert_eq!(sent.get(), 1);
        click(cx, SEND);
        press(cx, "enter");
        assert_eq!(sent.get(), 3);
        textarea.read_with(cx, |textarea, _| assert_eq!(textarea.value(), "a\nb"));
        assert!(cx.update(|window, cx| textarea.focus_handle(cx).is_focused(window)));
    }

    #[gpui::test]
    fn waits_for_the_files(cx: &mut TestAppContext) {
        let (_, sent, cx) = open(cx, |prompt| {
            prompt.attachments([Attachment::new("file", "report.pdf")])
        });
        press(cx, "enter");
        assert_eq!(sent.get(), 1, "a file is enough");

        let (_, sent, cx) = open(cx, |prompt| {
            prompt.attachment(Attachment::new("file", "report.pdf").state(AttachmentState::Loading))
        });
        press(cx, "a enter");
        assert_eq!(sent.get(), 0);
    }

    #[gpui::test]
    fn stops_while_the_answer_comes(cx: &mut TestAppContext) {
        let (_, sent, cx) = open(cx, |prompt| {
            prompt
                .running(true)
                .labels("Enviar", "Parar")
                .on_stop(|_, cx| cx.set_reduce_motion(true))
        });
        press(cx, "a enter");
        assert!(!cx.update(|_, cx| cx.reduce_motion()));
        click(cx, SEND);
        assert!(cx.update(|_, cx| cx.reduce_motion()));
        assert_eq!(sent.get(), 0);
    }

    #[gpui::test]
    fn a_click_beside_the_controls_focuses_the_text(cx: &mut TestAppContext) {
        let (textarea, _, cx) = open(cx, |prompt| {
            prompt
                .leading(Button::new("model", "Model"))
                .trailing(IconName::Mic)
        });
        cx.update(|window, cx| window.blur(cx));
        let bounds = cx.debug_bounds("subject").unwrap();
        let send = cx.debug_bounds(SEND).unwrap();
        let middle = gpui::point(bounds.center().x, send.center().y);
        cx.simulate_click(middle, gpui::Modifiers::default());
        assert!(cx.update(|window, cx| textarea.focus_handle(cx).is_focused(window)));
    }

    #[gpui::test]
    fn sends_nothing_while_disabled(cx: &mut TestAppContext) {
        let (textarea, sent, cx) = open(cx, |prompt| prompt);
        press(cx, "a");
        textarea.update(cx, |textarea, cx| {
            textarea.set_disabled(true, cx);
            textarea.set_invalid(true, cx);
        });
        cx.run_until_parked();
        click(cx, SEND);
        press(cx, "enter");
        assert_eq!(sent.get(), 0);
    }
}
