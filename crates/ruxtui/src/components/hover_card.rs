use std::time::Duration;

use gpui::{
    AnyElement, AnyWindowHandle, App, Context, ElementId, FocusHandle, HoverListenerMode,
    IntoElement, ParentElement, RenderOnce, Role, SharedString, StyleRefinement, Styled,
    Subscription, Task, Window, div, prelude::*, px, rems,
};

use super::{
    overlay::{self, Align, Placement, Side},
    presence,
};

const OPEN_DELAY: Duration = Duration::from_millis(700);
/// Also the time the pointer has to cross the gap between the trigger and the card.
const CLOSE_DELAY: Duration = Duration::from_millis(300);

const WIDTH: f32 = 256.;
const PADDING: f32 = 10.;
const MIN_HEIGHT: f32 = 64.;

struct State {
    /// Only tells whether focus is on the trigger. It is never a tab stop.
    trigger: FocusHandle,
    /// Only tells Tab what to skip.
    content: FocusHandle,
    over_trigger: bool,
    over_card: bool,
    focused: bool,
    open: bool,
    /// Whether it is open, or will be when the timer ends. After Escape it stays `true`
    /// until the pointer and focus leave, so the card does not come back by itself.
    wanted: bool,
    timer: Option<Task<()>>,
    escape: Option<Subscription>,
}

impl State {
    fn new(cx: &mut Context<Self>) -> Self {
        let content = cx.focus_handle();
        presence::skip(&content, cx);
        Self {
            trigger: cx.focus_handle(),
            content,
            over_trigger: false,
            over_card: false,
            focused: false,
            open: false,
            wanted: false,
            timer: None,
            escape: None,
        }
    }

    fn follow(&mut self, window: &Window, cx: &mut Context<Self>) {
        // Keyboard focus counts until it leaves, even if the pointer moves meanwhile.
        self.focused = self.trigger.contains_focused(window, cx)
            && (self.focused || window.last_input_was_keyboard());
        let wanted = self.over_trigger || self.over_card || self.focused;
        if wanted == self.wanted {
            return;
        }
        self.wanted = wanted;
        self.timer = (wanted != self.open).then(|| {
            let delay = if wanted { OPEN_DELAY } else { CLOSE_DELAY };
            let window = window.window_handle();
            cx.spawn(async move |state, cx| {
                cx.background_executor().timer(delay).await;
                // Only fails if the card has left the tree.
                let _ = state.update(cx, |state, cx| {
                    if wanted {
                        state.open(window, cx);
                    } else {
                        state.close(cx);
                    }
                });
            })
        });
    }

    fn open(&mut self, card_window: AnyWindowHandle, cx: &mut Context<Self>) {
        self.open = true;
        let state = cx.weak_entity();
        // The pointer can open the card with focus anywhere, or nowhere, so a key
        // listener on the element would miss Escape.
        self.escape = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape" && window.window_handle() == card_window {
                let _ = state.update(cx, |state, cx| state.close(cx));
                cx.stop_propagation();
            }
        }));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        // The card leaves the tree and cannot report that the pointer left it.
        self.over_card = false;
        self.timer = None;
        self.escape = None;
        cx.notify();
    }
}

/// Card with a preview of what its trigger leads to, such as a profile behind a name.
///
/// It opens when the pointer rests on the trigger or the trigger gets keyboard focus,
/// and closes shortly after they leave. The pointer can move into the card. Escape or a
/// click outside closes it.
///
/// The card never takes focus and Tab skips what is inside it. Touch users may never see
/// it either, so its content must also be available somewhere else, such as the page
/// that the trigger opens.
///
/// [`Styled`] methods adjust the card, for example `.w(px(320.))`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{HoverCard, Link};
/// let author = Link::new("author", "Ana Souza").href("https://example.com/ana");
/// HoverCard::new("author-card", "About Ana Souza", author)
///     .child("Maintains the design system.");
/// ```
#[derive(IntoElement)]
pub struct HoverCard {
    id: ElementId,
    label: SharedString,
    trigger: AnyElement,
    side: Side,
    align: Align,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl HoverCard {
    /// Creates a card attached to `trigger`, which should be a control, such as a
    /// [`Link`](super::Link), so that the keyboard reaches it. Screen readers use `label`
    /// as the name of the card. The `id` must be unique in the window.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        trigger: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            trigger: trigger.into_any_element(),
            side: Side::default(),
            align: Align::default(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Side of the trigger where it opens. The default is below.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// How it lines up with the trigger. The default is centered.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
}

impl ParentElement for HoverCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for HoverCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HoverCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| State::new(cx));
        state.update(cx, |state, cx| state.follow(window, cx));
        let (open, trigger_focus, content_focus) = {
            let state = state.read(cx);
            (state.open, state.trigger.clone(), state.content.clone())
        };

        let trigger = div()
            .id("trigger")
            .flex_none()
            .track_focus(&trigger_focus)
            // A trigger that takes no focus must not pass it to this wrapper.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover({
                let state = state.clone();
                move |hovered, _, cx| {
                    state.update(cx, |state, cx| {
                        state.over_trigger = *hovered;
                        cx.notify();
                    });
                }
            })
            .child(self.trigger)
            .into_any_element();
        let (wrapper, bounds) = overlay::trigger(&self.id, [trigger], window, cx);
        // Its natural size, so that empty space next to the trigger does not open it.
        let wrapper = wrapper.id(self.id).flex().flex_none();
        if !open {
            return wrapper;
        }

        let placement = Placement::new(self.side, self.align);
        let max_height = placement
            .room(bounds, window.viewport_size().height)
            .max(px(MIN_HEIGHT));
        let mut content = overlay::surface(cx)
            .id("content")
            .role(Role::Group)
            .aria_label(self.label)
            .debug_selector(|| "ruxtui-hover-card".into())
            .track_focus(&content_focus)
            // Before the controls inside: focus would be lost when the card closes.
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover({
                let state = state.clone();
                move |hovered, _, cx| {
                    state.update(cx, |state, cx| {
                        state.over_card = *hovered && state.open;
                        cx.notify();
                    });
                }
            })
            .w(px(WIDTH))
            .max_h(max_height)
            .overflow_y_scroll()
            .p(rems(PADDING / 16.))
            .children(self.children);
        content.style().refine(&self.style);

        wrapper.child(overlay::popup(
            bounds,
            placement,
            move |_, cx| state.update(cx, |state, cx| state.close(cx)),
            content,
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{Entity, Modifiers, Render, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button, Dialog, Theme, app_root,
        components::testing::{click, press, size_of, wait},
    };

    struct Page {
        side: Side,
        in_dialog: bool,
        with_card: bool,
        plain_trigger: bool,
        width: Option<f32>,
        log: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Page {
        fn new() -> Self {
            Self {
                side: Side::Bottom,
                in_dialog: false,
                with_card: true,
                plain_trigger: false,
                width: None,
                log: Rc::default(),
            }
        }

        fn button(&self, name: &'static str) -> impl IntoElement + use<> {
            let log = self.log.clone();
            div()
                .debug_selector(move || name.into())
                .child(Button::new(name, name).on_click(move |_, _, _| log.borrow_mut().push(name)))
        }

        fn card(&self) -> HoverCard {
            let trigger = if self.plain_trigger {
                div()
                    .debug_selector(|| "trigger".into())
                    .child("Plain text")
                    .into_any_element()
            } else {
                self.button("trigger").into_any_element()
            };
            HoverCard::new("card", "Preview", trigger)
                .side(self.side)
                .align(Align::Start)
                .when_some(self.width, |this, width| this.w(px(width)))
                .child("Preview")
                .child(self.button("inside"))
        }
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let card = self.with_card.then(|| self.card());
            let page = div()
                .flex()
                .items_start()
                .p(px(150.))
                .child(self.button("before"));
            if self.in_dialog {
                let log = self.log.clone();
                page.child(
                    Dialog::new("dialog", "Dialog")
                        .open(true)
                        .on_close(move |_, _| log.borrow_mut().push("closed"))
                        // Takes the focus, which would be lost with the card.
                        .child(self.button("after"))
                        .children(card),
                )
            } else {
                page.children(card).child(self.button("after"))
            }
        }
    }

    struct Root(Entity<Page>);

    impl Render for Root {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            app_root(cx).child(self.0.clone())
        }
    }

    fn show(cx: &mut TestAppContext, page: Page) -> (Entity<Page>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let page = cx.new(|_| page);
        let root = page.clone();
        let (_, cx) = cx.add_window_view(|_, _| Root(root));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (page, cx)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("ruxtui-hover-card").is_some()
    }

    fn pressed(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<&'static str> {
        page.read_with(cx, |page, _| page.log.take())
    }

    fn hover(cx: &mut VisualTestContext, selector: &'static str) {
        let position = cx.debug_bounds(selector).expect("painted").center();
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.run_until_parked();
    }

    fn leave(cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::default());
        cx.run_until_parked();
    }

    fn open_by_hover(cx: &mut VisualTestContext) {
        hover(cx, "trigger");
        wait(cx, 700);
        assert!(is_open(cx));
    }

    #[gpui::test]
    fn opens_and_closes_after_a_delay(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, Page::new());
        hover(cx, "trigger");
        wait(cx, 650);
        assert!(!is_open(cx));
        wait(cx, 50);
        assert!(is_open(cx));

        let trigger = cx.debug_bounds("trigger").unwrap();
        let card = cx.debug_bounds("ruxtui-hover-card").unwrap();
        assert_eq!(card.top() - trigger.bottom(), px(4.));
        assert_eq!(card.left(), trigger.left());
        assert_eq!(size_of(cx, "ruxtui-hover-card").0, WIDTH);

        leave(cx);
        wait(cx, 250);
        assert!(is_open(cx));
        wait(cx, 50);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn a_passing_pointer_does_not_open_it(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, Page::new());
        hover(cx, "trigger");
        wait(cx, 500);
        leave(cx);
        wait(cx, 100);
        hover(cx, "trigger");
        wait(cx, 500);
        assert!(!is_open(cx), "the delay starts again");
        leave(cx);
        wait(cx, 2000);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn the_pointer_can_move_into_it_and_back(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::new());
        open_by_hover(cx);
        leave(cx);
        wait(cx, 200);
        hover(cx, "ruxtui-hover-card");
        wait(cx, 2000);
        assert!(is_open(cx));
        click(cx, "inside");
        assert_eq!(pressed(&page, cx), ["inside"]);
        assert!(is_open(cx));

        hover(cx, "trigger");
        wait(cx, 2000);
        assert!(is_open(cx));
        hover(cx, "ruxtui-hover-card");
        leave(cx);
        wait(cx, 300);
        assert!(!is_open(cx));
        open_by_hover(cx);
    }

    #[gpui::test]
    fn keyboard_focus_opens_it(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::new());
        press(cx, "tab tab");
        wait(cx, 650);
        assert!(!is_open(cx));
        wait(cx, 50);
        assert!(is_open(cx));
        leave(cx);
        wait(cx, 2000);
        assert!(is_open(cx), "a moving pointer does not close it");
        press(cx, "enter");
        assert_eq!(pressed(&page, cx), ["trigger"], "focus stays on it");

        press(cx, "tab");
        wait(cx, 300);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn focus_by_mouse_does_not_hold_it_open(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, Page::new());
        click(cx, "trigger");
        open_by_hover(cx);
        leave(cx);
        wait(cx, 300);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn tab_skips_what_is_inside(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::new());
        open_by_hover(cx);
        press(
            cx,
            "tab enter tab enter tab enter tab enter shift-tab enter",
        );
        assert!(is_open(cx));
        assert_eq!(
            pressed(&page, cx),
            ["before", "trigger", "after", "before", "after"]
        );
    }

    #[gpui::test]
    fn clicks_do_not_move_focus_to_the_card(cx: &mut TestAppContext) {
        let mut page = Page::new();
        page.plain_trigger = true;
        let (page, cx) = show(cx, page);
        press(cx, "tab");
        open_by_hover(cx);
        for target in ["trigger", "ruxtui-hover-card", "inside"] {
            click(cx, target);
            press(cx, "enter");
            assert_eq!(pressed(&page, cx).last(), Some(&"before"), "{target}");
        }
    }

    #[gpui::test]
    fn escape_closes_it_wherever_focus_is(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, Page::new());
        open_by_hover(cx);
        press(cx, "a");
        wait(cx, 2000);
        assert!(is_open(cx), "other keys do not close it");
        press(cx, "escape");
        assert!(!is_open(cx), "nothing has focus");
        wait(cx, 2000);
        assert!(!is_open(cx), "it does not come back under a still pointer");

        leave(cx);
        open_by_hover(cx);
        hover(cx, "ruxtui-hover-card");
        press(cx, "escape");
        assert!(!is_open(cx), "the pointer is on the card");
        wait(cx, 2000);
        assert!(!is_open(cx));

        leave(cx);
        press(cx, "tab tab");
        wait(cx, 700);
        assert!(is_open(cx));
        press(cx, "escape");
        assert!(!is_open(cx), "the trigger has focus");
        wait(cx, 2000);
        assert!(!is_open(cx));
        press(cx, "tab shift-tab");
        wait(cx, 700);
        assert!(is_open(cx), "it opens again when focus returns");
    }

    #[gpui::test]
    fn a_click_outside_closes_it(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, Page::new());
        press(cx, "tab tab");
        wait(cx, 700);
        click(cx, "trigger");
        assert!(is_open(cx));
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::default());
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn escape_leaves_the_dialog_around_it_open(cx: &mut TestAppContext) {
        let mut page = Page::new();
        page.in_dialog = true;
        let (page, cx) = show(cx, page);
        wait(cx, 200);
        open_by_hover(cx);
        press(cx, "escape");
        assert!(!is_open(cx));
        assert!(pressed(&page, cx).is_empty());
        press(cx, "escape");
        assert_eq!(pressed(&page, cx), ["closed"]);
    }

    #[gpui::test]
    fn can_leave_the_page_while_open(cx: &mut TestAppContext) {
        let mut page = Page::new();
        page.in_dialog = true;
        let (page, cx) = show(cx, page);
        wait(cx, 200);
        open_by_hover(cx);
        page.update(cx, |page, cx| {
            page.with_card = false;
            cx.notify();
        });
        wait(cx, 0);
        assert!(!is_open(cx));
        press(cx, "escape");
        assert_eq!(pressed(&page, cx), ["closed"], "it no longer takes Escape");
    }

    #[gpui::test]
    fn opens_on_other_sides_in_both_themes(cx: &mut TestAppContext) {
        for (side, theme) in [(Side::Right, Theme::light()), (Side::Top, Theme::dark())] {
            let mut page = Page::new();
            page.side = side;
            page.width = Some(120.);
            let (_, cx) = show(cx, page);
            cx.update(|_, cx| theme.apply(cx));
            open_by_hover(cx);
            let trigger = cx.debug_bounds("trigger").unwrap();
            let card = cx.debug_bounds("ruxtui-hover-card").unwrap();
            assert_eq!(card.size.width, px(120.));
            if side == Side::Right {
                assert_eq!(card.left() - trigger.right(), px(4.));
            } else {
                assert_eq!(trigger.top() - card.bottom(), px(4.));
            }
        }
    }
}
