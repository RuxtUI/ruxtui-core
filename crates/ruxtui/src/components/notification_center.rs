use std::rc::Rc;

use gpui::{
    App, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton, ParentElement, RenderOnce,
    Role, SharedString, Styled, Window, div, prelude::*, px, rems, transparent_black,
};

use super::{
    Badge, BadgeVariant, Button, ButtonVariant, EmptyState, Icon, IconName, ScrollArea,
    ToastVariant, Tooltip, focus,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

const GROUP: &str = "ruxtui-notification";
const DOT: f32 = 0.5;

type ItemHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Words of a [`NotificationCenter`]. The default is English.
#[derive(Clone, Debug)]
pub struct NotificationCenterNames {
    /// Button that marks everything as read.
    pub read_all: SharedString,
    /// Button that removes everything.
    pub clear: SharedString,
    /// Button that removes one notification.
    pub dismiss: SharedString,
    /// Says that a notification is new, to screen readers.
    pub unread: SharedString,
    /// Shown when there is nothing.
    pub empty: SharedString,
}

impl Default for NotificationCenterNames {
    fn default() -> Self {
        Self {
            read_all: "Mark all as read".into(),
            clear: "Clear all".into(),
            dismiss: "Dismiss".into(),
            unread: "Unread".into(),
            empty: "No notifications".into(),
        }
    }
}

/// List of what happened while the user was not looking, with what is new marked.
///
/// It fills its container and scrolls when it has to: put it in a
/// [`Popover`](super::Popover), a [`Sheet`](super::Sheet) or a column of the window. The
/// caller keeps the notifications, newest first, and changes them in the handlers.
///
/// The list is one stop for Tab. The arrows move in it, Enter opens a notification and
/// Delete dismisses it.
///
/// ```
/// # use ruxtui::{NotificationCenter, NotificationItem, ToastVariant};
/// NotificationCenter::new("notifications", "Notifications")
///     .items([
///         NotificationItem::new("deploy", "Deploy failed", "2 min ago")
///             .description("The build of the website stopped.")
///             .variant(ToastVariant::Destructive)
///             .unread(true),
///         NotificationItem::new("invite", "Ana joined the project", "Yesterday"),
///     ])
///     .on_open(|index, _window, _cx| println!("{index}"))
///     .on_dismiss(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct NotificationCenter {
    id: ElementId,
    title: SharedString,
    items: Vec<NotificationItem>,
    names: NotificationCenterNames,
    on_open: Option<ItemHandler>,
    on_dismiss: Option<ItemHandler>,
    on_read_all: Option<Handler>,
    on_clear: Option<Handler>,
}

impl NotificationCenter {
    /// Creates an empty list. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            items: Vec::new(),
            names: NotificationCenterNames::default(),
            on_open: None,
            on_dismiss: None,
            on_read_all: None,
            on_clear: None,
        }
    }

    /// Sets the notifications, newest first.
    pub fn items(mut self, items: impl IntoIterator<Item = NotificationItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Replaces the English words.
    pub fn names(mut self, names: NotificationCenterNames) -> Self {
        self.names = names;
        self
    }

    /// Called with the position of the notification that the user opens.
    pub fn on_open(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Lets the user remove notifications. It is called with the position of one.
    pub fn on_dismiss(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Shows a button that marks everything as read, while something is not.
    pub fn on_read_all(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_read_all = Some(Rc::new(handler));
        self
    }

    /// Shows a button that removes everything, while there is something.
    pub fn on_clear(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }
}

/// Entry of a [`NotificationCenter`].
///
/// ```
/// # use ruxtui::{IconName, NotificationItem};
/// NotificationItem::new("comment", "Ana commented on your file", "5 min ago")
///     .description("\"Can we make the title shorter?\"")
///     .icon(IconName::MessageSquare)
///     .unread(true);
/// ```
pub struct NotificationItem {
    id: ElementId,
    title: SharedString,
    time: SharedString,
    description: Option<SharedString>,
    variant: ToastVariant,
    icon: Option<IconName>,
    unread: bool,
}

impl NotificationItem {
    /// Creates an entry that was read. The `time` is a text such as "2 min ago". The
    /// `id` must be unique in the list.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        time: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            time: time.into(),
            description: None,
            variant: ToastVariant::default(),
            icon: None,
            unread: false,
        }
    }

    /// Adds text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the icon and its color, the same as in a [`Toast`](super::Toast).
    pub fn variant(mut self, variant: ToastVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Replaces the icon of the variant. Without either, it shows a bell.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Marks it as new.
    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = unread;
        self
    }

    fn announcement(&self, unread: &SharedString) -> SharedString {
        let unread = self.unread.then_some(unread);
        let parts: Vec<_> = unread
            .into_iter()
            .chain(&self.description)
            .chain([&self.time])
            .map(AsRef::as_ref)
            .collect();
        parts.join("\n").into()
    }
}

/// What the rows share.
struct List {
    focus: Rc<[FocusHandle]>,
    names: NotificationCenterNames,
    on_open: Option<ItemHandler>,
    on_dismiss: Option<ItemHandler>,
}

impl List {
    fn row(
        &self,
        index: usize,
        item: NotificationItem,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let (hover, muted) = (colors.muted, colors.muted_foreground);
        let focus = &self.focus[index];
        let focus_visible = focus::is_visible(focus, window);
        let announcement = item.announcement(&self.names.unread);
        let icon = item
            .icon
            .or_else(|| item.variant.icon())
            .unwrap_or(IconName::Bell);

        let texts = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .when(item.unread, |this| this.font_weight(weight::MEDIUM))
                    .child(item.title.clone()),
            )
            .children(
                item.description
                    .map(|description| div().text_color(muted).child(description)),
            )
            .child(
                div()
                    .mt(space::XS)
                    .text_token(text::XS)
                    .text_color(muted)
                    .child(item.time),
            );
        let dot = div()
            .debug_selector(move || format!("ruxtui-notification-unread-{index}"))
            .size(rems(DOT))
            .rounded_full()
            .bg(colors.primary);
        let dismiss = self.on_dismiss.clone().map(|handler| {
            div()
                .id("dismiss")
                .debug_selector(move || format!("ruxtui-notification-dismiss-{index}"))
                .role(Role::Button)
                .aria_label(self.names.dismiss.clone())
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.radius_sm())
                .bg(hover)
                .text_color(muted)
                .invisible()
                .group_hover(GROUP, |style| style.visible())
                .hover(|style| style.text_color(colors.foreground))
                // Keeps the press from opening the notification.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    handler(&index, window, cx);
                })
                .child(Icon::new(IconName::X))
        });

        let row = div()
            .id("notification")
            .debug_selector(move || format!("ruxtui-notification-{index}"))
            .role(Role::Button)
            .aria_label(item.title)
            .aria_description(announcement)
            .group(GROUP)
            .relative()
            .flex()
            .items_start()
            .gap(space::MD)
            .p(space::MD)
            .rounded(theme.radius)
            .border_1()
            .border_color(transparent_black())
            .hover(|style| style.bg(hover))
            .child(
                div()
                    .flex_none()
                    .mt(px(2.))
                    .text_color(item.variant.color(colors).unwrap_or(muted))
                    .child(Icon::new(icon)),
            )
            .child(texts)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(rems(1.5))
                    .when(item.unread, |this| this.child(dot))
                    .children(dismiss),
            )
            .when(focus_visible, |this| {
                this.child(focus::inner_ring(colors.ring).rounded(theme.radius))
            });
        let row = focus::track(row, focus, cx).when_some(self.on_open.clone(), |this, handler| {
            this.cursor_pointer()
                .on_click(move |_, window, cx| handler(&index, window, cx))
        });
        div().id(item.id).role(Role::ListItem).child(row)
    }

    fn on_key_down(&self) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let focus = self.focus.clone();
        let on_dismiss = self.on_dismiss.clone();
        move |event, window, cx| {
            if focus::rove(&focus, event, window, cx).is_some() {
                return;
            }
            let key = event.keystroke.key.as_str();
            let (Some(handler), "delete" | "backspace") = (&on_dismiss, key) else {
                return;
            };
            let Some(index) = focus.iter().position(|handle| handle.is_focused(window)) else {
                return;
            };
            cx.stop_propagation();
            // The one that takes its place, or the last one.
            if let Some(next) = focus
                .get(index + 1)
                .or_else(|| index.checked_sub(1).map(|previous| &focus[previous]))
            {
                window.focus(next, cx);
            }
            handler(&index, window, cx);
        }
    }
}

fn header_button(
    id: &'static str,
    name: SharedString,
    icon: IconName,
    handler: Handler,
) -> Tooltip {
    Tooltip::new((id, 0usize), name.clone()).child(
        Button::icon_only(id, name, icon)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .on_click(move |_, window, cx| handler(window, cx)),
    )
}

impl RenderOnce for NotificationCenter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { names, items, .. } = self;
        let unread = items.iter().filter(|item| item.unread).count();
        let is_empty = items.is_empty();
        let ids = items
            .iter()
            .map(|item| ElementId::from((item.id.clone(), "focus")));
        let list = List {
            focus: focus::roving(ids, 0, window, cx).into(),
            names,
            on_open: self.on_open,
            on_dismiss: self.on_dismiss,
        };
        let rows: Vec<_> = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| list.row(index, item, window, cx))
            .collect();
        let colors = &cx.theme().colors;

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::SM)
            .h(rems(3.))
            .px(space::MD)
            .border_b_1()
            .border_color(colors.border)
            .child(div().font_weight(weight::MEDIUM).child(self.title.clone()))
            .when(unread > 0, |this| {
                this.child(Badge::new(unread.to_string()).variant(BadgeVariant::Secondary))
            })
            .child(div().flex_1())
            .children(self.on_read_all.filter(|_| unread > 0).map(|handler| {
                header_button(
                    "read-all",
                    list.names.read_all.clone(),
                    IconName::CheckCheck,
                    handler,
                )
            }))
            .children(self.on_clear.filter(|_| !is_empty).map(|handler| {
                header_button("clear", list.names.clear.clone(), IconName::Trash, handler)
            }));
        let content = if is_empty {
            EmptyState::new(list.names.empty.clone())
                .icon(IconName::BellOff)
                .into_any_element()
        } else {
            div()
                .id("list")
                .role(Role::List)
                .aria_label(self.title.clone())
                .flex()
                .flex_col()
                .p(space::XS)
                .on_key_down(list.on_key_down())
                .children(rows)
                .into_any_element()
        };

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .size_full()
            .text_token(text::BASE)
            .text_color(colors.foreground)
            .child(header)
            .child(
                ScrollArea::new("notifications", self.title)
                    .flex_1()
                    .min_h_0()
                    .child(content),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, press};

    #[derive(Clone, Default)]
    struct State {
        ids: Rc<RefCell<Vec<&'static str>>>,
        unread: Rc<RefCell<Vec<&'static str>>>,
        opened: Rc<RefCell<Vec<usize>>>,
    }

    fn open<'a>(cx: &'a mut TestAppContext, state: &State) -> &'a mut VisualTestContext {
        *state.ids.borrow_mut() = vec!["a", "b", "c"];
        *state.unread.borrow_mut() = vec!["a", "b"];
        let state = state.clone();
        draw(cx, move || {
            let (opened, dismissed, read, cleared) =
                (state.clone(), state.clone(), state.clone(), state.clone());
            div().w(px(360.)).h(px(400.)).child(
                NotificationCenter::new("center", "Notifications")
                    .items(state.ids.borrow().iter().map(|id| {
                        NotificationItem::new(*id, *id, "now")
                            .description("text")
                            .unread(state.unread.borrow().contains(id))
                    }))
                    .on_open(move |index, _, _| opened.opened.borrow_mut().push(*index))
                    .on_dismiss(move |index, window, _| {
                        dismissed.ids.borrow_mut().remove(*index);
                        window.refresh();
                    })
                    .on_read_all(move |window, _| {
                        read.unread.borrow_mut().clear();
                        window.refresh();
                    })
                    .on_clear(move |window, _| {
                        cleared.ids.borrow_mut().clear();
                        window.refresh();
                    }),
            )
        })
    }

    #[gpui::test]
    fn opens_with_the_pointer_and_the_keyboard(cx: &mut TestAppContext) {
        let state = State::default();
        let cx = open(cx, &state);
        click(cx, "ruxtui-notification-2");
        press(cx, "up enter");
        assert_eq!(*state.opened.borrow(), [2, 1]);
    }

    #[gpui::test]
    fn dismisses_without_opening(cx: &mut TestAppContext) {
        let state = State::default();
        let cx = open(cx, &state);
        let row = cx.debug_bounds("ruxtui-notification-0").unwrap().center();
        cx.simulate_mouse_move(row, None, Modifiers::default());
        click(cx, "ruxtui-notification-dismiss-0");
        assert_eq!(*state.ids.borrow(), ["b", "c"]);
        assert!(state.opened.borrow().is_empty());
    }

    #[gpui::test]
    fn delete_moves_the_focus_to_a_neighbor(cx: &mut TestAppContext) {
        let state = State::default();
        let cx = open(cx, &state);
        click(cx, "ruxtui-notification-1");
        press(cx, "delete enter delete enter delete");
        assert!(state.ids.borrow().is_empty());
        assert_eq!(*state.opened.borrow(), [1, 1, 0]);
    }

    #[gpui::test]
    fn marks_everything_as_read(cx: &mut TestAppContext) {
        let state = State::default();
        let cx = open(cx, &state);
        assert!(cx.debug_bounds("ruxtui-notification-unread-1").is_some());
        assert!(cx.debug_bounds("ruxtui-notification-unread-2").is_none());
        press(cx, "tab enter");
        assert!(cx.debug_bounds("ruxtui-notification-unread-1").is_none());
        assert_eq!(state.ids.borrow().len(), 3);
    }

    #[gpui::test]
    fn clears_everything(cx: &mut TestAppContext) {
        let state = State::default();
        let cx = open(cx, &state);
        press(cx, "tab tab enter");
        assert!(state.ids.borrow().is_empty());
    }

    #[test]
    fn says_what_is_new() {
        let item = NotificationItem::new("a", "Title", "now").description("text");
        assert_eq!(item.announcement(&"Unread".into()), "text\nnow");
        let item = item.unread(true);
        assert_eq!(item.announcement(&"Unread".into()), "Unread\ntext\nnow");
    }
}
