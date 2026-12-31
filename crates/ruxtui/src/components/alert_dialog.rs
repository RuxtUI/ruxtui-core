use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, RenderOnce, SharedString, Window};

use super::{Button, ButtonVariant, Dialog};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Question that the user must answer before going on.
///
/// It is controlled, like [`Dialog`]: render it always, set [`open`](Self::open), and
/// close it in both [`on_cancel`](Self::on_cancel) and [`on_confirm`](Self::on_confirm).
/// Escape cancels and a click outside does nothing. Focus starts on the cancel button,
/// so pressing Enter by mistake is safe.
///
/// ```
/// # use ruxtui::AlertDialog;
/// AlertDialog::new("delete", "Delete this project?")
///     .description("Its deployments stop at once. This cannot be undone.")
///     .cancel_label("Keep project")
///     .confirm_label("Delete")
///     .destructive(true)
///     .open(true)
///     .on_cancel(|_window, _cx| { /* ... */ })
///     .on_confirm(|_window, _cx| { /* ... */ });
/// ```
#[derive(IntoElement)]
pub struct AlertDialog {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    cancel_label: SharedString,
    confirm_label: SharedString,
    destructive: bool,
    open: bool,
    on_cancel: Option<Handler>,
    on_confirm: Option<Handler>,
}

impl AlertDialog {
    /// Creates a closed question with the buttons Cancel and Continue. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            cancel_label: "Cancel".into(),
            confirm_label: "Continue".into(),
            destructive: false,
            open: false,
            on_cancel: None,
            on_confirm: None,
        }
    }

    /// What happens if the user confirms.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Text of the button that changes nothing.
    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Text of the button that goes on. Name the action, such as "Delete".
    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    /// Marks the action as one that deletes or cannot be undone.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called by the cancel button and by Escape.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Called by the confirm button.
    pub fn on_confirm(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AlertDialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let button = |id: &'static str, label, variant, handler: Option<Handler>| {
            let button = Button::new(id, label).variant(variant);
            match handler {
                Some(handler) => button.on_click(move |_, window, cx| handler(window, cx)),
                None => button,
            }
        };
        let confirm = if self.destructive {
            ButtonVariant::Destructive
        } else {
            ButtonVariant::Primary
        };

        let mut dialog = Dialog::new(self.id, self.title)
            .question()
            .open(self.open)
            .action(button(
                "cancel",
                self.cancel_label,
                ButtonVariant::Outline,
                self.on_cancel.clone(),
            ))
            .action(button(
                "confirm",
                self.confirm_label,
                confirm,
                self.on_confirm,
            ));
        if let Some(description) = self.description {
            dialog = dialog.description(description);
        }
        if let Some(cancel) = self.on_cancel {
            dialog = dialog.on_close(move |window, cx| cancel(window, cx));
        }
        dialog
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        Modifiers, ParentElement as _, Pixels, Styled as _, TestAppContext, VisualTestContext, div,
        point, px,
    };

    use super::*;
    use crate::{
        Theme,
        components::testing::{click, draw, press, size_of, wait},
    };

    #[derive(Clone, Default)]
    struct Answers {
        open: Rc<Cell<bool>>,
        given: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Answers {
        fn answer(&self, answer: &'static str) -> impl Fn(&mut Window, &mut App) + 'static {
            let this = self.clone();
            move |window, _| {
                this.given.borrow_mut().push(answer);
                this.open.set(false);
                window.refresh();
            }
        }

        fn take(&self) -> Vec<&'static str> {
            self.given.take()
        }

        fn ask(&self, cx: &mut VisualTestContext) {
            self.open.set(true);
            cx.update(|window, _| window.refresh());
            wait(cx, 200);
        }
    }

    /// A page with a button that asks again, to see where the focus goes.
    fn page(cx: &mut TestAppContext, destructive: bool) -> (Answers, &mut VisualTestContext) {
        let answers = Answers::default();
        let state = answers.clone();
        let cx = draw(cx, move || {
            let open = state.open.clone();
            div()
                .size(px(100.))
                .child(Button::new("ask", "Ask").on_click(move |_, window, _| {
                    open.set(true);
                    window.refresh();
                }))
                .child(
                    AlertDialog::new("question", "Delete this project?")
                        .description("This cannot be undone.")
                        .confirm_label("Delete")
                        .destructive(destructive)
                        .open(state.open.get())
                        .on_cancel(state.answer("cancel"))
                        .on_confirm(state.answer("confirm")),
                )
        });
        (answers, cx)
    }

    fn is_shown(cx: &mut VisualTestContext) -> bool {
        wait(cx, 200);
        cx.debug_bounds("ruxtui-dialog").is_some()
    }

    fn click_from_the_corner(cx: &mut VisualTestContext, left: f32) {
        let panel = cx.debug_bounds("ruxtui-dialog").expect("painted");
        let position = panel.bottom_right() - point(px(left), px(33.));
        cx.simulate_click(position, Modifiers::default());
    }

    #[gpui::test]
    fn starts_on_cancel_and_tab_stays_on_the_two_buttons(cx: &mut TestAppContext) {
        for destructive in [false, true] {
            let (answers, cx) = page(cx, destructive);
            for (keys, expected) in [
                ("enter", "cancel"),
                ("tab enter", "confirm"),
                ("tab tab enter", "cancel"),
                ("shift-tab space", "confirm"),
            ] {
                answers.ask(cx);
                press(cx, keys);
                assert_eq!(answers.take(), [expected], "{keys}");
                assert!(!is_shown(cx));
            }
        }
    }

    #[gpui::test]
    fn escape_cancels_and_gives_the_focus_back(cx: &mut TestAppContext) {
        let (answers, cx) = page(cx, true);
        press(cx, "tab enter");
        assert!(is_shown(cx));
        press(cx, "escape");
        assert_eq!(answers.take(), ["cancel"]);
        assert!(!is_shown(cx));
        press(cx, "enter");
        assert!(is_shown(cx), "focus is back on the button");
    }

    #[gpui::test]
    fn a_click_outside_does_nothing(cx: &mut TestAppContext) {
        let (answers, cx) = page(cx, true);
        answers.ask(cx);
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
        click(cx, "ruxtui-dialog");
        assert!(is_shown(cx));
        assert!(answers.take().is_empty());
        assert!(cx.debug_bounds("ruxtui-dialog-close").is_none());
        press(cx, "escape");
        assert_eq!(answers.take(), ["cancel"], "it keeps the keyboard");
    }

    #[gpui::test]
    fn answers_with_the_mouse(cx: &mut TestAppContext) {
        let (answers, cx) = page(cx, true);
        answers.ask(cx);
        click_from_the_corner(cx, 30.);
        assert_eq!(answers.take(), ["confirm"]);
        answers.ask(cx);
        click_from_the_corner(cx, 110.);
        assert_eq!(answers.take(), ["cancel"]);
    }

    #[gpui::test]
    fn tells_screen_readers_that_it_is_an_alert(cx: &mut TestAppContext) {
        let (answers, cx) = page(cx, true);
        cx.simulate_accessibility_activation();
        answers.ask(cx);
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap();
        for expected in [
            r#""role": "AlertDialog""#,
            r#""label": "Delete this project?""#,
            r#""description": "This cannot be undone.""#,
            r#""label": "Cancel""#,
            r#""label": "Delete""#,
        ] {
            assert!(tree.contains(expected), "{expected}");
        }
    }

    #[gpui::test]
    fn keeps_its_measurements_in_both_themes(cx: &mut TestAppContext) {
        let (answers, cx) = page(cx, true);
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            answers.ask(cx);
            // Border and padding, header of 24 + 6 + 20, gap, and footer of 1 + 16 + 32 + 16
            // that covers the bottom padding.
            assert_eq!(
                size_of(cx, "ruxtui-dialog"),
                (384., 1. + 16. + 50. + 16. + 65. + 1.)
            );
        }
    }

    #[gpui::test]
    fn works_without_description_and_handlers(cx: &mut TestAppContext) {
        let cx = draw(cx, || AlertDialog::new("question", "Continue?").open(true));
        press(cx, "enter tab enter escape");
        assert!(is_shown(cx));
        let height: Pixels = cx.debug_bounds("ruxtui-dialog").unwrap().size.height;
        assert_eq!(height, px(123.));
    }
}
