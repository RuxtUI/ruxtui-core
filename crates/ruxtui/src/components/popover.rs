use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Window, prelude::*, px, rems,
};

use super::{
    Button, focus,
    overlay::{self, Align, Placement, Side},
};
use crate::{FocusNext, FocusPrevious};

const WIDTH: f32 = 288.;
/// Narrowest content of a field. Otherwise it is as wide as the field.
const MIN_FIELD_WIDTH: f32 = 144.;
const PADDING: f32 = 10.;
const MIN_HEIGHT: f32 = 64.;

type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

enum Trigger {
    Button(Box<Button>),
    /// Control that opens and closes the popover by itself and fills the width.
    Field {
        label: SharedString,
        control: AnyElement,
    },
}

/// Content that opens next to a button, over the page.
///
/// It is controlled: the caller keeps whether it is open and updates it in
/// [`on_open_change`](Self::on_open_change), which runs when the button is activated, on
/// Escape and on a click outside. Give it the button: Popover replaces its `on_click`,
/// and screen readers use its label as the name of the content.
///
/// Focus moves into the content when it opens, Tab stays inside, and focus goes back to
/// the control that had it on close.
///
/// [`Styled`] methods adjust the content, for example `.w(px(320.))`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, Popover};
/// Popover::new("share", Button::new("share-button", "Share"))
///     .open(true)
///     .on_open_change(|open, _window, _cx| println!("{open}"))
///     .child("Anyone with the link can view.");
/// ```
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: Trigger,
    open: bool,
    side: Side,
    align: Align,
    children: Vec<AnyElement>,
    on_open_change: Option<OpenHandler>,
    style: StyleRefinement,
}

impl Popover {
    /// Creates a closed popover attached to `trigger`. The `id` must be unique in the
    /// window.
    pub fn new(id: impl Into<ElementId>, trigger: Button) -> Self {
        Self::attached(id.into(), Trigger::Button(Box::new(trigger)))
    }

    /// Popover of a form field, which handles its own clicks and keys. Screen readers
    /// use `label` as the name of the content.
    pub(super) fn of_field(id: ElementId, label: SharedString, control: AnyElement) -> Self {
        Self::attached(id, Trigger::Field { label, control })
    }

    fn attached(id: ElementId, trigger: Trigger) -> Self {
        Self {
            id,
            trigger,
            open: false,
            side: Side::default(),
            align: Align::default(),
            children: Vec::new(),
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Side of the button where it opens. The default is below.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// How it lines up with the button. The default is centered.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Called with the new state when the user opens or closes it.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.open;
        let focus = focus::follow_open(&self.id, open, window, cx);
        let set_open = self.on_open_change.unwrap_or_else(|| Rc::new(|_, _, _| {}));

        let fills_width = matches!(self.trigger, Trigger::Field { .. });
        let (label, trigger) = match self.trigger {
            Trigger::Button(button) => {
                let label = button.label.clone();
                let toggle = set_open.clone();
                let mut button = button.on_click(move |_, window, cx| toggle(&!open, window, cx));
                button.expanded = Some(open);
                (label, button.into_any_element())
            }
            Trigger::Field { label, control } => (label, control),
        };
        let (wrapper, bounds) = overlay::trigger(&self.id, [trigger], window, cx);
        let wrapper = wrapper.id(self.id).map(|this| {
            if fills_width {
                this.w_full()
            } else {
                // Its natural size, so that the layer is centered on the button.
                this.flex().flex_none()
            }
        });
        if !open {
            return wrapper;
        }

        let placement = Placement::new(self.side, self.align);
        let max_height = placement
            .room(bounds, window.viewport_size().height)
            .max(px(MIN_HEIGHT));
        let trap = |step: fn(&mut Window, &mut App)| {
            let content = focus.clone();
            move |window: &mut Window, cx: &mut App| focus::step_within(&content, step, window, cx)
        };
        let (next, previous) = (trap(Window::focus_next), trap(Window::focus_prev));
        let width = if fills_width {
            bounds.size.width.max(px(MIN_FIELD_WIDTH))
        } else {
            px(WIDTH)
        };
        let mut content = overlay::surface(cx)
            .id("content")
            .role(Role::Dialog)
            .aria_label(label)
            .debug_selector(|| "ruxtui-popover".into())
            .track_focus(&focus)
            .tab_group()
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
            .w(width)
            .max_h(max_height)
            .overflow_y_scroll()
            .gap(rems(PADDING / 16.))
            .p(rems(PADDING / 16.))
            .children(self.children);
        content.style().refine(&self.style);

        let escape = set_open.clone();
        wrapper
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    escape(&false, window, cx);
                    cx.stop_propagation();
                }
            })
            .child(overlay::popup(
                bounds,
                placement,
                move |window, cx| set_open(&false, window, cx),
                content,
            ))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{
        Context, Entity, Modifiers, Pixels, Point, Render, TestAppContext, VisualTestContext, div,
        point,
    };

    use super::*;
    use crate::{
        Dialog, Select, Theme, app_root,
        components::testing::{click, press, size_of},
    };

    struct Page {
        open: bool,
        in_dialog: bool,
        with_controls: bool,
        side: Side,
        choice: Option<usize>,
        log: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Page {
        fn new() -> Self {
            Self {
                open: false,
                in_dialog: false,
                with_controls: true,
                side: Side::Bottom,
                choice: None,
                log: Rc::default(),
            }
        }

        fn button(&self, name: &'static str) -> impl IntoElement + use<> {
            let log = self.log.clone();
            div()
                .debug_selector(move || name.into())
                .child(Button::new(name, name).on_click(move |_, _, _| log.borrow_mut().push(name)))
        }

        fn popover(&self, cx: &mut Context<Self>) -> Popover {
            let popover = Popover::new("popover", Button::new("trigger", "Trigger"))
                .open(self.open)
                .side(self.side)
                .align(Align::Start)
                .on_open_change(cx.listener(|page, open: &bool, _, cx| {
                    page.open = *open;
                    cx.notify();
                }));
            if !self.with_controls {
                return popover.child("Only text");
            }
            popover
                .child(self.button("first"))
                .child(
                    Select::new("select", "Select")
                        .options(["One", "Two", "Three"])
                        .selected(self.choice)
                        .on_change(cx.listener(|page, index: &usize, _, cx| {
                            page.choice = Some(*index);
                            cx.notify();
                        })),
                )
                .w(px(240.))
        }
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let popover = div()
                .debug_selector(|| "popover-trigger".into())
                .child(self.popover(cx));
            app_root(cx)
                .flex()
                .items_start()
                .p(px(200.))
                .child(self.button("before"))
                .map(|this| {
                    if self.in_dialog {
                        let page = cx.weak_entity();
                        this.child(
                            Dialog::new("dialog", "Dialog")
                                .open(true)
                                .on_close(move |_, cx| {
                                    page.update(cx, |page, _| page.log.borrow_mut().push("closed"))
                                        .unwrap();
                                })
                                .child(popover),
                        )
                    } else {
                        this.child(popover)
                    }
                })
        }
    }

    fn show(cx: &mut TestAppContext, page: Page) -> (Entity<Page>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let (page, cx) = cx.add_window_view(|_, _| page);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (page, cx)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("ruxtui-popover").is_some()
    }

    fn pressed(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<&'static str> {
        page.read_with(cx, |page, _| page.log.take())
    }

    fn click_at(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_click(position, Modifiers::default());
    }

    #[gpui::test]
    fn the_button_opens_and_closes_it(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, Page::new());
        assert!(!is_open(cx));
        click(cx, "popover-trigger");
        assert!(is_open(cx));
        let trigger = cx.debug_bounds("popover-trigger").unwrap();
        let content = cx.debug_bounds("ruxtui-popover").unwrap();
        assert_eq!(content.top() - trigger.bottom(), px(4.));
        assert_eq!(content.left(), trigger.left());
        assert_eq!(size_of(cx, "ruxtui-popover").0, 240.);
        click(cx, "popover-trigger");
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn focus_goes_in_stays_in_and_comes_back(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::new());
        press(cx, "tab tab enter");
        assert!(is_open(cx));
        press(cx, "enter");
        assert_eq!(pressed(&page, cx), ["first"]);
        press(cx, "tab tab enter");
        assert_eq!(pressed(&page, cx), ["first"], "Tab goes around inside");
        press(cx, "shift-tab shift-tab enter");
        assert_eq!(pressed(&page, cx), ["first"], "and backwards");

        press(cx, "escape");
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(is_open(cx), "focus is back on the button");
    }

    #[gpui::test]
    fn escape_works_without_controls(cx: &mut TestAppContext) {
        let mut page = Page::new();
        page.with_controls = false;
        let (_, cx) = show(cx, page);
        press(cx, "tab tab space");
        assert!(is_open(cx));
        assert_eq!(size_of(cx, "ruxtui-popover").0, WIDTH);
        press(cx, "tab escape");
        assert!(!is_open(cx));
        press(cx, "space");
        assert!(is_open(cx));
    }

    #[gpui::test]
    fn a_click_outside_closes_it_and_keeps_its_focus(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::new());
        click(cx, "popover-trigger");
        click(cx, "ruxtui-popover");
        assert!(is_open(cx), "a click inside keeps it");
        click(cx, "before");
        assert!(!is_open(cx));
        assert_eq!(pressed(&page, cx), ["before"]);
        press(cx, "enter");
        assert_eq!(pressed(&page, cx), ["before"], "focus is not taken back");

        click(cx, "popover-trigger");
        click_at(cx, point(px(5.), px(5.)));
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(is_open(cx), "an empty area gives focus back to the button");
    }

    #[gpui::test]
    fn a_select_inside_opens_over_it(cx: &mut TestAppContext) {
        let (page, cx) = show(cx, Page::new());
        press(cx, "tab tab enter tab down");
        assert!(cx.debug_bounds("ruxtui-select-list").is_some());
        let content = cx.debug_bounds("ruxtui-popover").unwrap();
        let option = cx.debug_bounds("ruxtui-option-2").unwrap();
        assert!(option.center().y > content.bottom());
        click(cx, "ruxtui-option-2");
        assert!(is_open(cx), "the list is not outside");
        assert_eq!(page.read_with(cx, |page, _| page.choice), Some(2));

        press(cx, "down escape");
        assert!(is_open(cx), "Escape closes the list first");
        press(cx, "escape");
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn works_inside_a_dialog(cx: &mut TestAppContext) {
        let mut page = Page::new();
        page.in_dialog = true;
        let (page, cx) = show(cx, page);
        press(cx, "enter");
        assert!(is_open(cx));
        press(cx, "enter");
        click(cx, "first");
        assert_eq!(pressed(&page, cx), ["first", "first"]);
        press(cx, "escape");
        assert!(!is_open(cx));
        assert!(pressed(&page, cx).is_empty(), "the dialog stays open");

        press(cx, "enter");
        assert!(is_open(cx), "focus is back on the button");
        let dialog = cx.debug_bounds("ruxtui-dialog").unwrap();
        click_at(cx, dialog.origin + point(px(20.), px(20.)));
        assert!(!is_open(cx));
        assert!(pressed(&page, cx).is_empty(), "the dialog stays open");
    }

    #[gpui::test]
    fn can_start_open_on_any_side_in_both_themes(cx: &mut TestAppContext) {
        for (side, theme) in [(Side::Right, Theme::light()), (Side::Top, Theme::dark())] {
            let mut page = Page::new();
            page.open = true;
            page.side = side;
            let (_, cx) = show(cx, page);
            cx.update(|_, cx| theme.apply(cx));
            assert!(is_open(cx));
            let trigger = cx.debug_bounds("popover-trigger").unwrap();
            let content = cx.debug_bounds("ruxtui-popover").unwrap();
            if side == Side::Right {
                assert_eq!(content.left() - trigger.right(), px(4.));
            } else {
                assert_eq!(trigger.top() - content.bottom(), px(4.));
            }
        }
    }

    #[gpui::test]
    fn long_content_scrolls_and_a_missing_handler_is_fine(cx: &mut TestAppContext) {
        let cx = crate::components::testing::draw(cx, || {
            Popover::new("tall", Button::new("open", "Open"))
                .open(true)
                .child(div().flex_none().h(px(5000.)))
        });
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let window_height = cx.update(|window, _| window.viewport_size().height);
        let content = cx.debug_bounds("ruxtui-popover").unwrap();
        assert!(content.bottom() <= window_height);
        press(cx, "escape");
        assert!(is_open(cx), "the caller decides");
    }
}
