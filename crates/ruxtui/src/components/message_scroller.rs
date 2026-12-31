use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, ScrollHandle,
    SharedString, StyleRefinement, Styled, Window, div, point, prelude::*, px,
};

use super::{Button, ButtonVariant, IconName, ScrollArea, presence};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

/// Conversation that stays at its end while messages arrive or grow.
///
/// It opens at the end. When the user scrolls up it stops following, and a button to go
/// back shows up. Give it a height with the [`Styled`] methods, for example
/// `.h(px(400.))` or `.flex_1()`, and put the messages in it as children. It draws all of
/// them, so load a very long history in parts.
///
/// ```
/// # use gpui::{ParentElement, Styled, px};
/// # use ruxtui::{Bubble, Message, MessageScroller};
/// MessageScroller::new("chat", "Chat with Ana")
///     .h(px(400.))
///     .child(Message::new("message-1", "Ana").bubble(Bubble::new("Hi!")));
/// ```
#[derive(IntoElement)]
pub struct MessageScroller {
    id: ElementId,
    label: SharedString,
    button_label: SharedString,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl MessageScroller {
    /// Creates an empty conversation. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            button_label: "Go to the end".into(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Changes the name of the button that goes to the end, for other languages.
    pub fn button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.button_label = label.into();
        self
    }
}

impl ParentElement for MessageScroller {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for MessageScroller {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn is_at_end(scroll: &ScrollHandle) -> bool {
    scroll.offset().y + scroll.max_offset().y <= px(1.)
}

impl RenderOnce for MessageScroller {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window
            .use_keyed_state((self.id.clone(), "messages"), cx, |_, _| {
                ScrollHandle::new()
            })
            .read(cx)
            .clone();
        // What the last frame showed, plus what the user scrolled since.
        let follows = is_at_end(&scroll);
        if follows {
            scroll.scroll_to_bottom();
        }
        let shown = presence::progress(presence::DURATION, &self.id, !follows, window, cx);
        let background = cx.theme().colors.background;

        let mut scroller = div().relative().flex().flex_col().min_w_0().min_h_0();
        scroller.style().refine(&self.style);
        scroller
            .child(
                ScrollArea::new(self.id.clone(), self.label)
                    .handle(scroll.clone())
                    .flex_auto()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::XL)
                            .p(space::LG)
                            .children(self.children),
                    ),
            )
            .when(shown > 0., |this| {
                this.child(
                    div()
                        .absolute()
                        .bottom(space::LG)
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .opacity(shown)
                        .child(
                            div()
                                .debug_selector(|| "ruxtui-message-scroller-end".into())
                                .occlude()
                                .rounded(px(999.))
                                .bg(background)
                                .child(
                                    Button::icon_only(
                                        (self.id, "end"),
                                        self.button_label,
                                        IconName::ArrowDown,
                                    )
                                    .variant(ButtonVariant::Outline)
                                    .size(ControlSize::Sm)
                                    .rounded(px(999.))
                                    .on_click(
                                        move |_, window, _| {
                                            let end = -scroll.max_offset().y;
                                            scroll.set_offset(point(Pixels::ZERO, end));
                                            window.refresh();
                                        },
                                    ),
                                ),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, press, wait};

    const END: &str = "ruxtui-message-scroller-end";

    /// A conversation of 200 by 200 with messages of 100 and padding of 16.
    fn open(cx: &mut TestAppContext) -> (Rc<Cell<f32>>, &mut VisualTestContext) {
        let height = Rc::new(Cell::new(100.));
        let content = height.clone();
        let cx = draw(cx, move || {
            MessageScroller::new("chat", "Chat").size(px(200.)).child(
                div()
                    .debug_selector(|| "messages".into())
                    .flex_none()
                    .h(px(content.get())),
            )
        });
        (height, cx)
    }

    fn grow(cx: &mut VisualTestContext, height: &Cell<f32>, value: f32) {
        height.set(value);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    /// Distance from the end of the messages to the end of the view.
    fn below(cx: &mut VisualTestContext) -> f32 {
        let view = cx.debug_bounds("subject").unwrap().bottom() - px(16.);
        (cx.debug_bounds("messages").unwrap().bottom() - view).into()
    }

    fn wheel(cx: &mut VisualTestContext, distance: f32) {
        let position = cx.debug_bounds("subject").unwrap().center();
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(distance))),
            ..Default::default()
        });
        wait(cx, 200);
    }

    #[gpui::test]
    fn follows_the_end_while_it_grows(cx: &mut TestAppContext) {
        let (height, cx) = open(cx);
        for value in [500., 520., 900.] {
            grow(cx, &height, value);
            assert_eq!(below(cx), 0., "{value}");
        }
        assert!(cx.debug_bounds(END).is_none());
    }

    #[gpui::test]
    fn stays_where_the_user_scrolled_to(cx: &mut TestAppContext) {
        let (height, cx) = open(cx);
        grow(cx, &height, 500.);
        wheel(cx, 40.);
        assert_eq!(below(cx), 40.);
        grow(cx, &height, 600.);
        assert_eq!(below(cx), 140.);

        wheel(cx, -140.);
        grow(cx, &height, 700.);
        assert_eq!(below(cx), 0., "follows again from the end");
    }

    #[gpui::test]
    fn the_button_goes_back_to_the_end(cx: &mut TestAppContext) {
        let (height, cx) = open(cx);
        grow(cx, &height, 500.);
        press(cx, "tab home");
        wait(cx, 200);
        assert!(below(cx) > 200.);
        click(cx, END);
        assert_eq!(below(cx), 0.);
        wait(cx, 200);
        wait(cx, 200);
        assert!(cx.debug_bounds(END).is_none());
    }
}
