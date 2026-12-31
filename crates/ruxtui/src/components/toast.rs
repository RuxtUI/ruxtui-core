use std::{collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    AnimationExt as _, App, BoxShadow, ClickEvent, Context, Div, Empty, Entity, FocusHandle,
    Global, HoverListenerMode, Hsla, IntoElement, ParentElement, Render, RenderOnce, Role,
    SharedString, Styled, Task, Window, WindowId, accesskit::Live, anchored, black, deferred, div,
    point, prelude::*, px, rems,
};

use super::{Button, ButtonVariant, Icon, IconName, LiveRegion, overlay, window_frame};
use crate::{
    ActiveTheme, ThemeColors,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

// Measurements of Sonner, which shadcn uses for its toasts.
const WIDTH: f32 = 356.;
const GAP: f32 = 14.;
const TIMEOUT: Duration = Duration::from_secs(4);
const VISIBLE: usize = 3;

const SLIDE: f32 = 16.;
/// `rounded-2xl` in shadcn.
const RADIUS_RATIO: f32 = 1.8;
/// Lets the 28px buttons fit the 18px line without making the toast taller.
const BUTTON_OVERHANG: f32 = 5.;

/// Appearance of a [`Toast`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastVariant {
    /// Neutral, with no icon.
    #[default]
    Default,
    /// Something worked.
    Success,
    /// Something worth knowing.
    Info,
    /// Something that may need care.
    Warning,
    /// Something went wrong. It interrupts what a screen reader is saying.
    Destructive,
}

impl ToastVariant {
    pub(super) fn icon(self) -> Option<IconName> {
        match self {
            Self::Default => None,
            Self::Success => Some(IconName::CircleCheck),
            Self::Info => Some(IconName::Info),
            Self::Warning => Some(IconName::TriangleExclamationPoint),
            Self::Destructive => Some(IconName::OctagonX),
        }
    }

    pub(super) fn color(self, colors: &ThemeColors) -> Option<Hsla> {
        match self {
            Self::Default => None,
            Self::Info => Some(colors.info),
            Self::Success => Some(colors.success),
            Self::Warning => Some(colors.warning),
            Self::Destructive => Some(colors.destructive),
        }
    }
}

type ActionHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Short notice that appears in the corner of the window and leaves by itself.
///
/// Call [`show`](Self::show) from any event handler. [`app_root`](crate::app_root)
/// draws the toasts, so the window has to be built from it. They appear above dialogs
/// and never take the focus. Screen readers announce them.
///
/// A toast stays for 4 seconds. The time stops while the pointer is over the toasts or
/// the focus is inside one. Only the newest three are visible: an older one comes back
/// if there is room again before its time ends.
///
/// Do not put here what the user must not miss. Use [`Alert`](super::Alert) or
/// [`Dialog`](super::Dialog) for that.
///
/// ```
/// # use gpui::{App, Window};
/// # use ruxtui::{Toast, ToastVariant};
/// fn archive(window: &mut Window, cx: &mut App) {
///     Toast::new("Project archived")
///         .description("It no longer appears in the list.")
///         .variant(ToastVariant::Success)
///         .action("Undo", |_, _window, _cx| { /* ... */ })
///         .show(window, cx);
/// }
/// ```
#[must_use = "a toast appears only after `show`"]
pub struct Toast {
    title: SharedString,
    description: Option<SharedString>,
    variant: ToastVariant,
    action: Option<(SharedString, ActionHandler)>,
    timeout: Option<Duration>,
}

impl Toast {
    /// Creates a toast. Nothing appears until [`show`](Self::show).
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            variant: ToastVariant::default(),
            action: None,
            timeout: Some(TIMEOUT),
        }
    }

    /// Adds text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: ToastVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shows one button, which also closes the toast. Offer the same action somewhere
    /// else too, because the toast may leave before the user gets to it.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Sets how long it stays.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Keeps it until the user closes it or [`ToastId::dismiss`] is called.
    pub fn no_timeout(mut self) -> Self {
        self.timeout = None;
        self
    }

    /// Shows the toast in `window`. Keep the returned id to dismiss it from code.
    pub fn show(self, window: &mut Window, cx: &mut App) -> ToastId {
        if !cx.has_global::<Toasts>() {
            cx.set_global(Toasts::default());
            cx.on_window_closed(|cx, window| {
                cx.global_mut::<Toasts>().stacks.remove(&window);
            })
            .detach();
        }
        let window_id = window.window_handle().window_id();
        let stack = match stack_of(window_id, cx) {
            Some(stack) => stack,
            None => {
                let stack = cx.new(|_| Stack::default());
                cx.global_mut::<Toasts>()
                    .stacks
                    .insert(window_id, stack.clone());
                // The window has no view of the new stack to notify yet.
                window.refresh();
                stack
            }
        };
        let toasts = cx.global_mut::<Toasts>();
        let id = ToastId(toasts.next_id);
        toasts.next_id += 1;
        stack.update(cx, |stack, cx| stack.push(id, self, window, cx));
        id
    }

    fn announcement(&self) -> SharedString {
        match &self.description {
            Some(description) => format!("{}\n{description}", self.title).into(),
            None => self.title.clone(),
        }
    }
}

/// Identifies a toast on screen, to dismiss it from code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

impl ToastId {
    /// Closes the toast. Does nothing if it has already left. `window` is the one that
    /// shows it.
    pub fn dismiss(self, window: &mut Window, cx: &mut App) {
        if let Some(stack) = stack_of(window.window_handle().window_id(), cx) {
            stack.update(cx, |stack, cx| stack.remove(self, window, cx));
        }
    }
}

#[derive(Default)]
struct Toasts {
    stacks: HashMap<WindowId, Entity<Stack>>,
    next_id: u64,
}

impl Global for Toasts {}

fn stack_of(window: WindowId, cx: &App) -> Option<Entity<Stack>> {
    cx.try_global::<Toasts>()?.stacks.get(&window).cloned()
}

/// Draws the toasts of the window. Takes no space in the layout.
#[derive(IntoElement)]
pub(crate) struct ToastHost;

impl RenderOnce for ToastHost {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match stack_of(window.window_handle().window_id(), cx) {
            Some(stack) => stack.into_any_element(),
            None => Empty.into_any_element(),
        }
    }
}

struct Countdown {
    /// A closure because GPUI does not export the type of its clock's instants.
    elapsed: Box<dyn Fn(&App) -> Duration>,
    _timer: Task<()>,
}

struct Entry {
    id: ToastId,
    toast: Toast,
    focus: FocusHandle,
    time_left: Option<Duration>,
    countdown: Option<Countdown>,
    /// Was hidden by newer toasts. Coming back is not news.
    announced: bool,
}

#[derive(Default)]
struct Stack {
    /// Oldest first.
    entries: Vec<Entry>,
    hovered: bool,
    /// What had the focus before it entered a toast.
    restore: Option<FocusHandle>,
}

impl Stack {
    fn push(&mut self, id: ToastId, toast: Toast, window: &mut Window, cx: &mut Context<Self>) {
        self.entries.push(Entry {
            id,
            focus: cx.focus_handle(),
            time_left: toast.timeout,
            toast,
            countdown: None,
            announced: false,
        });
        if let Some(index) = self.first_visible().checked_sub(1) {
            let hidden = &mut self.entries[index];
            hidden.announced = true;
            let focus = hidden.focus.clone();
            self.take_focus_out_of(&focus, window, cx);
        }
        cx.notify();
    }

    fn remove(&mut self, id: ToastId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return;
        };
        let entry = self.entries.remove(index);
        self.take_focus_out_of(&entry.focus, window, cx);
        cx.notify();
    }

    fn first_visible(&self) -> usize {
        self.entries.len().saturating_sub(VISIBLE)
    }

    fn take_focus_out_of(&self, toast: &FocusHandle, window: &mut Window, cx: &mut App) {
        if !toast.contains_focused(window, cx) {
            return;
        }
        match &self.restore {
            Some(restore) => window.focus(restore, cx),
            None => window.blur(cx),
        }
    }

    fn follow_attention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The listener is gone with the last toast, so nothing else resets it.
        self.hovered &= !self.entries.is_empty();
        let focused = self
            .entries
            .iter()
            .any(|entry| entry.focus.contains_focused(window, cx));
        if !focused {
            self.restore = window.focused(cx);
        }
        let paused = self.hovered || focused;
        for entry in &mut self.entries {
            if paused {
                entry.pause(cx);
            } else {
                entry.resume(window, cx);
            }
        }
    }
}

impl Entry {
    fn pause(&mut self, cx: &App) {
        if let (Some(countdown), Some(time_left)) = (self.countdown.take(), &mut self.time_left) {
            *time_left = time_left.saturating_sub((countdown.elapsed)(cx));
        }
    }

    fn resume(&mut self, window: &Window, cx: &mut Context<Stack>) {
        let Some(time_left) = self.time_left.filter(|_| self.countdown.is_none()) else {
            return;
        };
        let id = self.id;
        let started = cx.background_executor().now();
        self.countdown = Some(Countdown {
            elapsed: Box::new(move |cx| cx.background_executor().now() - started),
            _timer: cx.spawn_in(window, async move |stack, cx| {
                cx.background_executor().timer(time_left).await;
                // Only fails if the window has just been closed.
                let _ = stack.update_in(cx, |stack, window, cx| stack.remove(id, window, cx));
            }),
        });
    }

    fn politeness(&self) -> Live {
        match self.toast.variant {
            _ if self.announced => Live::Off,
            ToastVariant::Destructive => Live::Assertive,
            _ => Live::Polite,
        }
    }

    fn render(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let colors = &theme.colors;
        let toast = &self.toast;
        let id = self.id;

        let icon = toast.variant.icon().map(|icon| {
            div()
                .flex_none()
                .when_some(toast.variant.color(colors), |this, color| {
                    this.text_color(color)
                })
                .child(Icon::new(icon))
        });
        let message = LiveRegion::around(
            "message",
            toast.announcement(),
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(rems(0.125))
                .child(div().font_weight(weight::MEDIUM).child(toast.title.clone()))
                .children(
                    toast
                        .description
                        .clone()
                        .map(|text| div().text_color(colors.muted_foreground).child(text)),
                ),
        )
        .politeness(self.politeness());
        let button = || div().flex_none().my(px(-BUTTON_OVERHANG));
        let action = toast.action.clone().map(|(label, handler)| {
            button()
                .debug_selector(move || format!("ruxtui-toast-action-{}", id.0))
                .child(Button::new("action", label).size(ControlSize::Sm).on_click(
                    move |event, window, cx| {
                        handler(event, window, cx);
                        id.dismiss(window, cx);
                    },
                ))
        });
        let close = button()
            .mr(px(-BUTTON_OVERHANG))
            .debug_selector(move || format!("ruxtui-toast-close-{}", id.0))
            .child(
                Button::icon_only("close", "Close", IconName::X)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .on_click(move |_, window, cx| id.dismiss(window, cx)),
            );

        div()
            .debug_selector(move || format!("ruxtui-toast-{}", id.0))
            .track_focus(&self.focus)
            // A click on the text must not take the focus from the page.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    id.dismiss(window, cx);
                    cx.stop_propagation();
                }
            })
            .relative()
            .flex()
            .items_center()
            .gap(space::SM)
            .w_full()
            .p(space::LG)
            .rounded(theme.radius * RADIUS_RATIO)
            .border_1()
            .border_color(colors.border)
            .bg(colors.popover)
            .shadow(vec![BoxShadow {
                color: black().opacity(0.1),
                offset: point(px(0.), px(4.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
                inset: false,
            }])
            .text_color(colors.popover_foreground)
            .text_token(text::SM)
            .children(icon)
            .child(message)
            .children(action)
            .child(close)
    }
}

impl Render for Stack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_attention(window, cx);
        if self.entries.is_empty() {
            return Empty.into_any_element();
        }

        let toasts = self.entries[self.first_visible()..].iter().map(|entry| {
            div()
                .id(("toast", entry.id.0))
                .child(entry.render(cx).with_animation(
                    "enter",
                    overlay::fade_in(),
                    |this, progress| this.top(px(SLIDE * (1. - progress))).opacity(progress),
                ))
        });
        let list = div()
            .id("ruxtui-toasts")
            .role(Role::Region)
            .aria_label("Notifications")
            .occlude()
            .on_hover(cx.listener(|stack, hovered, _, cx| {
                stack.hovered = *hovered;
                cx.notify();
            }))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .flex()
            .flex_col()
            .gap(px(GAP))
            .w_full()
            .max_w(px(WIDTH))
            .children(toasts);

        let window = window_frame::content_bounds(window);
        let corner = div()
            .flex()
            .flex_col()
            .items_end()
            .justify_end()
            .w(window.size.width)
            .h(window.size.height)
            .p(space::XL)
            .child(list);
        deferred(anchored().position(window.origin).child(corner))
            .with_priority(overlay::TOAST_LAYER)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{
        Dialog, Theme, app_root,
        components::testing::{click, draw, press},
    };

    const TOASTS: [&str; 5] = [
        "ruxtui-toast-0",
        "ruxtui-toast-1",
        "ruxtui-toast-2",
        "ruxtui-toast-3",
        "ruxtui-toast-4",
    ];

    /// Without motion, so that the toasts are in their place from the first frame.
    fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.update(|cx| cx.set_reduce_motion(true));
        draw(cx, || Button::new("page", "Page"))
    }

    fn show(cx: &mut VisualTestContext, toast: Toast) -> ToastId {
        let id = cx.update(|window, cx| toast.show(window, cx));
        cx.run_until_parked();
        id
    }

    fn visible(cx: &mut VisualTestContext) -> Vec<usize> {
        cx.run_until_parked();
        (0..TOASTS.len())
            .filter(|index| cx.debug_bounds(TOASTS[*index]).is_some())
            .collect()
    }

    fn wait(cx: &mut VisualTestContext, milliseconds: u64) {
        cx.executor()
            .advance_clock(Duration::from_millis(milliseconds));
        cx.run_until_parked();
    }

    fn point_at(cx: &mut VisualTestContext, selector: &'static str) {
        let center = cx.debug_bounds(selector).expect("painted").center();
        cx.simulate_mouse_move(center, None, Modifiers::default());
        cx.run_until_parked();
    }

    fn leave(cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
        cx.run_until_parked();
    }

    fn focus_page(cx: &mut VisualTestContext) -> FocusHandle {
        cx.simulate_keystrokes("tab");
        focused(cx).expect("the page has a control")
    }

    fn focused(cx: &mut VisualTestContext) -> Option<FocusHandle> {
        cx.update(|window, cx| window.focused(cx))
    }

    fn tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("active")
    }

    #[gpui::test]
    fn sits_in_the_corner_and_leaves_by_itself(cx: &mut TestAppContext) {
        let cx = window(cx);
        show(cx, Toast::new("Saved"));
        let bounds = cx.debug_bounds(TOASTS[0]).expect("painted");
        let viewport = cx.update(|window, _| window.viewport_size());
        assert_eq!(bounds.right(), viewport.width - px(24.));
        assert_eq!(bounds.bottom(), viewport.height - px(24.));
        assert_eq!(bounds.size, gpui::size(px(WIDTH), px(52.)));

        wait(cx, 3900);
        assert_eq!(visible(cx), [0]);
        wait(cx, 200);
        assert!(visible(cx).is_empty());
    }

    #[gpui::test]
    fn the_caller_sets_the_time(cx: &mut TestAppContext) {
        let cx = window(cx);
        show(cx, Toast::new("Quick").timeout(Duration::from_secs(1)));
        let kept = show(cx, Toast::new("Kept").no_timeout());
        wait(cx, 1100);
        assert_eq!(visible(cx), [1]);
        wait(cx, 60_000);
        assert_eq!(visible(cx), [1]);
        for _ in 0..2 {
            cx.update(|window, cx| kept.dismiss(window, cx));
            assert!(visible(cx).is_empty());
        }
    }

    #[gpui::test]
    fn dismissing_before_any_toast_does_nothing(cx: &mut TestAppContext) {
        let cx = window(cx);
        cx.update(|window, cx| ToastId(0).dismiss(window, cx));
        assert!(visible(cx).is_empty());
    }

    #[gpui::test]
    fn time_stops_under_the_pointer(cx: &mut TestAppContext) {
        let cx = window(cx);
        show(cx, Toast::new("Saved"));
        wait(cx, 3000);
        point_at(cx, TOASTS[0]);
        wait(cx, 60_000);
        assert_eq!(visible(cx), [0]);
        leave(cx);
        wait(cx, 900);
        assert_eq!(visible(cx), [0]);
        wait(cx, 200);
        assert!(visible(cx).is_empty());
    }

    #[gpui::test]
    fn time_stops_while_focus_is_inside(cx: &mut TestAppContext) {
        let cx = window(cx);
        let page = focus_page(cx);
        show(cx, Toast::new("Saved"));
        assert_eq!(focused(cx), Some(page.clone()), "it must not take focus");
        cx.simulate_keystrokes("tab");
        assert_ne!(focused(cx), Some(page.clone()));
        wait(cx, 60_000);
        assert_eq!(visible(cx), [0]);

        press(cx, "a");
        assert_eq!(visible(cx), [0]);
        press(cx, "escape");
        assert!(visible(cx).is_empty());
        assert_eq!(focused(cx), Some(page));
    }

    #[gpui::test]
    fn the_time_runs_again_when_the_focus_leaves(cx: &mut TestAppContext) {
        let cx = window(cx);
        show(cx, Toast::new("Saved"));
        cx.simulate_keystrokes("tab tab");
        wait(cx, 60_000);
        assert_eq!(visible(cx), [0]);
        cx.simulate_keystrokes("shift-tab");
        wait(cx, 4100);
        assert!(visible(cx).is_empty());
    }

    #[gpui::test]
    fn the_close_button_gives_the_focus_back(cx: &mut TestAppContext) {
        let cx = window(cx);
        let page = focus_page(cx);
        show(cx, Toast::new("First").no_timeout());
        show(cx, Toast::new("Second"));
        click(cx, "ruxtui-toast-close-0");
        assert_eq!(visible(cx), [1]);
        assert_eq!(focused(cx), Some(page));
        leave(cx);
        wait(cx, 4100);
        assert!(visible(cx).is_empty());
    }

    #[gpui::test]
    fn closing_without_a_previous_focus_leaves_none(cx: &mut TestAppContext) {
        let cx = window(cx);
        show(cx, Toast::new("Saved"));
        click(cx, "ruxtui-toast-close-0");
        assert!(visible(cx).is_empty());
        assert_eq!(focused(cx), None);
    }

    #[gpui::test]
    fn a_click_on_the_text_does_not_take_the_focus(cx: &mut TestAppContext) {
        let cx = window(cx);
        let page = focus_page(cx);
        show(cx, Toast::new("Saved"));
        click(cx, TOASTS[0]);
        assert_eq!(focused(cx), Some(page));
        assert_eq!(visible(cx), [0]);
    }

    #[gpui::test]
    fn the_action_runs_once_and_closes(cx: &mut TestAppContext) {
        let cx = window(cx);
        let runs = Rc::new(Cell::new(0));
        let counter = runs.clone();
        show(
            cx,
            Toast::new("Archived").action("Undo", move |_, window, cx| {
                counter.set(counter.get() + 1);
                Toast::new("Restored").show(window, cx);
            }),
        );
        click(cx, "ruxtui-toast-action-0");
        assert_eq!(runs.get(), 1);
        assert_eq!(visible(cx), [1]);
    }

    #[gpui::test]
    fn shows_the_newest_three(cx: &mut TestAppContext) {
        let cx = window(cx);
        let ids: Vec<_> = (0..5)
            .map(|_| show(cx, Toast::new("Notice").no_timeout()))
            .collect();
        assert_eq!(visible(cx), [2, 3, 4]);
        let bottom = |cx: &mut VisualTestContext, index: usize| {
            cx.debug_bounds(TOASTS[index]).unwrap().bottom()
        };
        assert_eq!(bottom(cx, 4) - bottom(cx, 3), px(52. + GAP));

        cx.update(|window, cx| ids[3].dismiss(window, cx));
        assert_eq!(visible(cx), [1, 2, 4]);
    }

    #[gpui::test]
    fn a_hidden_toast_does_not_keep_the_focus(cx: &mut TestAppContext) {
        let cx = window(cx);
        let page = focus_page(cx);
        show(cx, Toast::new("Oldest"));
        cx.simulate_keystrokes("tab");
        assert_ne!(focused(cx), Some(page.clone()));
        for _ in 0..3 {
            show(cx, Toast::new("Newer"));
        }
        assert_eq!(visible(cx), [1, 2, 3]);
        assert_eq!(focused(cx), Some(page));
    }

    #[gpui::test]
    fn is_announced_with_its_description(cx: &mut TestAppContext) {
        let cx = window(cx);
        show(cx, Toast::new("Saved").description("In your documents."));
        let tree = tree(cx);
        assert!(tree.contains("\"label\": \"Notifications\""));
        assert!(tree.contains("\"label\": \"Saved\\nIn your documents.\""));
        assert!(tree.contains("\"role\": \"Status\""));
    }

    #[gpui::test]
    fn is_announced_once(cx: &mut TestAppContext) {
        let cx = window(cx);
        let politeness = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                let stack = stack_of(window.window_handle().window_id(), cx).expect("created");
                let entries = &stack.read(cx).entries;
                entries.iter().map(Entry::politeness).collect::<Vec<_>>()
            })
        };
        show(cx, Toast::new("Saved"));
        show(cx, Toast::new("Failed").variant(ToastVariant::Destructive));
        assert_eq!(politeness(cx), [Live::Polite, Live::Assertive]);

        show(cx, Toast::new("Third"));
        let last = show(cx, Toast::new("Fourth"));
        cx.update(|window, cx| last.dismiss(window, cx));
        assert_eq!(visible(cx), [0, 1, 2]);
        let expected = [Live::Off, Live::Assertive, Live::Polite];
        assert_eq!(politeness(cx), expected, "it comes back in silence");
    }

    #[gpui::test]
    fn every_variant_renders_in_both_themes(cx: &mut TestAppContext) {
        let cx = window(cx);
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            for variant in [
                ToastVariant::Default,
                ToastVariant::Success,
                ToastVariant::Info,
                ToastVariant::Warning,
                ToastVariant::Destructive,
            ] {
                let id = show(cx, Toast::new("Notice").variant(variant));
                let shown = tree(cx).contains("\"label\": \"Notice\"");
                assert!(shown, "{variant:?}");
                cx.update(|window, cx| id.dismiss(window, cx));
            }
        }
    }

    #[gpui::test]
    fn slides_in_unless_motion_is_reduced(cx: &mut TestAppContext) {
        let cx = window(cx);
        let margin = cx.update(|window, _| window.viewport_size().height) - px(24.);
        for (index, reduced) in [true, false].into_iter().enumerate() {
            cx.update(|_, cx| cx.set_reduce_motion(reduced));
            let id = show(cx, Toast::new("Saved"));
            let bottom = cx.debug_bounds(TOASTS[index]).unwrap().bottom();
            assert_eq!(bottom == margin, reduced);
            cx.update(|window, cx| id.dismiss(window, cx));
        }
    }

    #[gpui::test]
    fn works_above_an_open_dialog(cx: &mut TestAppContext) {
        let closed = Rc::new(Cell::new(false));
        let undone = Rc::new(Cell::new(false));
        let cx = draw(cx, {
            let closed = closed.clone();
            move || {
                let closed = closed.clone();
                Dialog::new("dialog", "Settings")
                    .open(true)
                    .on_close(move |_, _| closed.set(true))
            }
        });
        let undo = undone.clone();
        show(
            cx,
            Toast::new("Deleted").action("Undo", move |_, _, _| undo.set(true)),
        );
        let in_dialog = focused(cx);
        assert!(in_dialog.is_some());
        click(cx, "ruxtui-toast-action-0");
        assert!(undone.get());
        assert!(!closed.get());
        assert_eq!(focused(cx), in_dialog);
    }

    struct Bare;

    impl Render for Bare {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            app_root(cx).flex().flex_col().gap(px(10.)).child(
                div()
                    .debug_selector(|| "first".into())
                    .flex_none()
                    .size(px(10.)),
            )
        }
    }

    #[gpui::test]
    fn takes_no_space_in_the_root(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let (_, cx) = cx.add_window_view(|_, _| Bare);
        let top = |cx: &mut VisualTestContext| cx.debug_bounds("first").unwrap().top();
        assert_eq!(top(cx), px(0.));
        show(cx, Toast::new("Saved"));
        assert_eq!(visible(cx), [0]);
        assert_eq!(top(cx), px(0.));
    }

    #[gpui::test]
    fn each_window_has_its_own_toasts(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let first = cx.add_window(|_, _| Bare);
        let second = cx.add_window(|_, _| Bare);
        let count = |cx: &mut TestAppContext| cx.update(|cx| cx.global::<Toasts>().stacks.len());
        for window in [first, second] {
            window
                .update(cx, |_, window, cx| Toast::new("Saved").show(window, cx))
                .unwrap();
        }
        assert_eq!(count(cx), 2);
        first
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        assert_eq!(count(cx), 1);
    }
}
