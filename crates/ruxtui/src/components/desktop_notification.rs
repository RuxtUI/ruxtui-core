use std::{collections::HashMap, rc::Rc};

use gpui::{
    App, Global, SharedString, SystemNotification, SystemNotificationAction,
    SystemNotificationResponse,
};

type Handler = Rc<dyn Fn(&mut App)>;

/// Notice from the system, which the user sees outside the window too.
///
/// Use it for news that arrive while the user does something else, such as the end of a
/// long task. For news about what the user is doing now, use [`Toast`](super::Toast).
///
/// The system needs to know who sends it: call [`App::set_app_identity`] when the
/// application starts, before opening a window. Without it, or if the user turned the
/// notifications off, nothing appears, and there is no way to know. The browser shows
/// none.
///
/// The library answers the clicks with [`App::on_system_notification_response`], so do not
/// set your own handler there.
///
/// ```
/// # use gpui::App;
/// # use ruxtui::DesktopNotification;
/// fn export_finished(cx: &mut App) {
///     DesktopNotification::new("export", "Export finished")
///         .body("24 photos are ready.")
///         .on_click(|cx| cx.activate(true))
///         .action("Open folder", |_cx| { /* ... */ })
///         .show(cx);
/// }
/// ```
#[must_use = "a notification appears only after `show`"]
pub struct DesktopNotification {
    tag: SharedString,
    title: SharedString,
    body: SharedString,
    actions: Vec<(SharedString, Handler)>,
    on_click: Option<Handler>,
}

/// What each notification on the screen does.
#[derive(Default)]
struct Handlers(HashMap<SharedString, (Vec<Handler>, Option<Handler>)>);

impl Global for Handlers {}

impl DesktopNotification {
    /// Describes a notification. A new one with the same `tag` takes the place of the one
    /// before. Nothing appears until [`show`](Self::show).
    pub fn new(tag: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            tag: tag.into(),
            title: title.into(),
            body: SharedString::default(),
            actions: Vec::new(),
            on_click: None,
        }
    }

    /// Adds text under the title.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = body.into();
        self
    }

    /// Adds a button. Not every system shows it, so offer the same action somewhere else
    /// too.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut App) + 'static,
    ) -> Self {
        self.actions.push((label.into(), Rc::new(handler)));
        self
    }

    /// Called when the user clicks the notification itself.
    pub fn on_click(mut self, handler: impl Fn(&mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Asks the system to show it.
    pub fn show(self, cx: &mut App) {
        if !cx.has_global::<Handlers>() {
            cx.set_global(Handlers::default());
            cx.on_system_notification_response(answer);
        }
        let (labels, handlers): (Vec<_>, Vec<_>) = self.actions.into_iter().unzip();
        let handlers = (handlers, self.on_click);
        let on_screen = &mut cx.global_mut::<Handlers>().0;
        on_screen.insert(self.tag.clone(), handlers);

        let actions = labels.into_iter().enumerate();
        cx.show_system_notification(SystemNotification {
            tag: self.tag,
            title: self.title,
            body: self.body,
            actions: actions
                .map(|(index, label)| SystemNotificationAction {
                    id: index.to_string().into(),
                    label,
                })
                .collect(),
        });
    }

    /// Takes the notification with this `tag` away. Some systems cannot do it.
    pub fn dismiss(tag: &str, cx: &mut App) {
        if cx.has_global::<Handlers>() {
            cx.global_mut::<Handlers>().0.remove(tag);
        }
        cx.dismiss_system_notification(tag).detach();
    }
}

fn answer(response: SystemNotificationResponse, cx: &mut App) {
    let on_screen = &mut cx.global_mut::<Handlers>().0;
    // The answer takes the notification off the screen.
    let Some((actions, on_click)) = on_screen.remove(&response.tag) else {
        return;
    };
    let handler = match response.action_id {
        Some(id) => id
            .parse()
            .ok()
            .and_then(|index: usize| actions.get(index).cloned()),
        None => on_click,
    };
    if let Some(handler) = handler {
        handler(cx);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::TestAppContext;

    use super::*;

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn show(cx: &mut TestAppContext) -> Log {
        let log = Log::default();
        let write = |text| {
            let log = log.clone();
            move |_: &mut App| log.borrow_mut().push(text)
        };
        let notification = DesktopNotification::new("export", "Export finished")
            .body("24 photos are ready.")
            .on_click(write("click"))
            .action("Open", write("open"))
            .action("Share", write("share"));
        cx.update(|cx| {
            cx.set_app_identity("com.example.photos", "Photos");
            notification.show(cx);
        });
        log
    }

    fn respond(cx: &TestAppContext, tag: &'static str, action: Option<&'static str>) {
        cx.simulate_system_notification_response(SystemNotificationResponse {
            tag: tag.into(),
            action_id: action.map(Into::into),
        });
    }

    #[gpui::test]
    fn the_system_gets_the_text_and_the_buttons(cx: &mut TestAppContext) {
        show(cx);
        let shown = cx.shown_system_notifications();
        assert_eq!(shown[0].title, "Export finished");
        assert_eq!(shown[0].body, "24 photos are ready.");
        let labels: Vec<_> = shown[0]
            .actions
            .iter()
            .map(|action| &action.label)
            .collect();
        assert_eq!(labels, ["Open", "Share"]);
    }

    #[gpui::test]
    fn each_answer_calls_its_own_handler(cx: &mut TestAppContext) {
        for (action, expected) in [(None, "click"), (Some("0"), "open"), (Some("1"), "share")] {
            let log = show(cx);
            respond(cx, "export", action);
            respond(cx, "export", action);
            assert_eq!(*log.borrow(), [expected], "answered once");
        }
    }

    #[gpui::test]
    fn an_unknown_answer_does_nothing(cx: &mut TestAppContext) {
        let log = show(cx);
        respond(cx, "import", None);
        respond(cx, "export", Some("9"));
        assert!(log.borrow().is_empty());
    }

    #[gpui::test]
    fn dismissing_forgets_the_handlers(cx: &mut TestAppContext) {
        cx.update(|cx| DesktopNotification::dismiss("none", cx));
        let log = show(cx);
        cx.update(|cx| DesktopNotification::dismiss("export", cx));
        respond(cx, "export", None);
        assert!(log.borrow().is_empty());
        assert_eq!(cx.dismissed_system_notifications(), ["none", "export"]);
    }
}
