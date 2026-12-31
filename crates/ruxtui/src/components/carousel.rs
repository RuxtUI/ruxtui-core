use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*, px, relative, rems,
};

use super::{Button, ButtonVariant, IconName, focus, presence};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

const DURATION: Duration = Duration::from_millis(300);
/// Side of the area that takes the click of a dot.
const DOT_AREA: f32 = 16.;
const DOT: f32 = 6.;

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Row of slides that shows one or a few at a time.
///
/// It is controlled: the caller keeps the index of the first slide on screen, passes it to
/// [`current`](Self::current) and updates it in [`on_change`](Self::on_change). It fills
/// the width of its container and is as tall as the tallest slide on screen.
///
/// The buttons at the sides and the dots under it move the slides, and so do Left and
/// Right while the focus is inside. Slides out of sight take neither focus nor clicks. It
/// never moves by itself, and it jumps instead of sliding when the application asks GPUI
/// for reduced motion.
///
/// ```
/// # use ruxtui::Carousel;
/// Carousel::new("tour", "What is new")
///     .slides(["Tabs that split", "Faster search", "New icons"])
///     .current(1)
///     .on_change(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    label: SharedString,
    slides: Vec<AnyElement>,
    current: usize,
    visible: usize,
    on_change: Option<ChangeHandler>,
}

impl Carousel {
    /// Creates a carousel without slides. Screen readers announce `label`. The `id` must
    /// be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            slides: Vec::new(),
            current: 0,
            visible: 1,
            on_change: None,
        }
    }

    /// Adds slides, in the order they appear.
    pub fn slides<E: IntoElement>(mut self, slides: impl IntoIterator<Item = E>) -> Self {
        let slides = slides.into_iter().map(IntoElement::into_any_element);
        self.slides.extend(slides);
        self
    }

    /// Sets the index of the first slide on screen.
    pub fn current(mut self, index: usize) -> Self {
        self.current = index;
        self
    }

    /// Sets how many slides are on screen at the same time. By default it is 1.
    ///
    /// # Panics
    ///
    /// If `count` is 0.
    pub fn visible(mut self, count: usize) -> Self {
        assert!(count > 0, "a carousel must show at least one slide");
        self.visible = count;
        self
    }

    /// Called with the index of the slide that comes first after the user moves.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// Draws the slides that are at least partly on screen, `position` slides from the start.
fn track(slides: Vec<AnyElement>, visible: usize, position: f32) -> impl IntoElement {
    let count = slides.len();
    let width = 1. / visible as f32;
    // While it moves, a part of two slides shows at the ends.
    let first = position.floor() as usize;
    let last = (position.ceil() as usize + visible).min(count);
    let shown = slides
        .into_iter()
        .enumerate()
        .skip(first)
        .take(last - first)
        .map(|(index, slide)| {
            div()
                .id(index)
                .role(Role::Group)
                .aria_label(format!("{} of {count}", index + 1))
                .debug_selector(move || format!("ruxtui-slide-{index}"))
                .flex_none()
                .w(relative(width))
                .pl(space::LG)
                .child(slide)
        });
    // The padding of the first slide goes out of sight.
    div().flex_1().min_w_0().overflow_hidden().child(
        div().ml(-space::LG).child(
            div()
                .relative()
                .left(relative((first as f32 - position) * width))
                .flex()
                .children(shown),
        ),
    )
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let last = self.slides.len().saturating_sub(self.visible);
        let current = self.current.min(last);
        let position = presence::glide(DURATION, &self.id, current as f32, false, window, cx);
        // The number of slides may have changed while it moved.
        let position = position.min(last as f32);

        let on_change = self.on_change;
        let go_to: ChangeHandler = Rc::new(move |index, window, cx| {
            if let Some(on_change) = &on_change
                && *index != current
                && *index <= last
            {
                on_change(index, window, cx);
            }
        });
        let handle = |name: &'static str, window: &mut Window, cx: &mut App| {
            focus::handle(&(self.id.clone(), name).into(), window, cx)
        };
        let (previous, next) = (handle("previous", window, cx), handle("next", window, cx));
        let (before, after) = (current.checked_sub(1), current + 1);
        // The slide that had the focus leaves, and a button that has nowhere to go cannot
        // keep it.
        let step = {
            let (previous, next) = (previous.clone(), next.clone());
            let go_to = go_to.clone();
            move |target: usize, window: &mut Window, cx: &mut App| {
                go_to(&target, window, cx);
                let goes_on = target > current;
                let on_button = previous.is_focused(window) || next.is_focused(window);
                if target == 0 || target >= last || !on_button {
                    let to_next = target == 0 || (target < last && goes_on);
                    window.focus(if to_next { &next } else { &previous }, cx);
                }
            }
        };
        let button = |id: &'static str, label: &'static str, icon, target: Option<usize>| {
            let step = step.clone();
            let mut button = Button::icon_only(id, label, icon)
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Sm)
                .disabled(target.is_none())
                .on_click(move |_, window, cx| {
                    if let Some(target) = target {
                        step(target, window, cx);
                    }
                });
            button.focus = Some(if id == "previous" {
                previous.clone()
            } else {
                next.clone()
            });
            div()
                .flex_none()
                .debug_selector(move || format!("ruxtui-carousel-{id}"))
                .child(button)
        };
        let after = (after <= last).then_some(after);
        let (back, forward) = (
            button("previous", "Previous slide", IconName::ChevronLeft, before),
            button("next", "Next slide", IconName::ChevronRight, after),
        );

        let colors = &cx.theme().colors;
        let (on, off) = (colors.foreground, colors.ring);
        let dots = (last > 0).then(|| {
            div()
                .flex()
                .justify_center()
                .children((0..=last).map(|index| {
                    let go_to = go_to.clone();
                    div()
                        .id(("dot", index))
                        .role(Role::Button)
                        .aria_label(format!("Go to slide {}", index + 1))
                        .debug_selector(move || format!("ruxtui-carousel-dot-{index}"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(DOT_AREA))
                        .cursor_pointer()
                        .on_click(move |_, window, cx| go_to(&index, window, cx))
                        .child(div().size(px(DOT)).rounded_full().bg(if index == current {
                            on
                        } else {
                            off
                        }))
                }))
        });

        div()
            .id(self.id.clone())
            .role(Role::Region)
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .on_key_down(move |event, window, cx| {
                let keystroke = &event.keystroke;
                if keystroke.modifiers.modified() {
                    return;
                }
                let target = match keystroke.key.as_str() {
                    "left" => before,
                    "right" => after,
                    _ => return,
                };
                if let Some(target) = target {
                    step(target, window, cx);
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rems(0.75))
                    .child(back)
                    .child(track(self.slides, self.visible, position))
                    .child(forward),
            )
            .children(dots)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, press, size_of, wait};

    const SLIDES: [&str; 5] = [
        "ruxtui-slide-0",
        "ruxtui-slide-1",
        "ruxtui-slide-2",
        "ruxtui-slide-3",
        "ruxtui-slide-4",
    ];

    fn show(
        cx: &mut TestAppContext,
        count: usize,
        visible: usize,
    ) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
        let current = Rc::new(Cell::new(0));
        let state = current.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            div().w(px(400.)).child(
                Carousel::new("carousel", "Photos")
                    .slides((0..count).map(|index| {
                        div()
                            .h(px(100.))
                            .child(Button::new(("slide", index), "Open").size(ControlSize::Sm))
                    }))
                    .visible(visible)
                    .current(state.get())
                    .on_change(move |index, window, _| {
                        state.set(*index);
                        window.refresh();
                    }),
            )
        });
        (current, cx)
    }

    /// Lets the movement end and returns the slides in the tree.
    fn on_screen(cx: &mut VisualTestContext) -> Vec<usize> {
        wait(cx, 400);
        wait(cx, 1);
        (0..SLIDES.len())
            .filter(|index| cx.debug_bounds(SLIDES[*index]).is_some())
            .collect()
    }

    #[gpui::test]
    fn the_buttons_move_one_slide(cx: &mut TestAppContext) {
        let (current, cx) = show(cx, 3, 1);
        assert_eq!(on_screen(cx), [0]);
        click(cx, "ruxtui-carousel-previous");
        assert_eq!(current.get(), 0);
        click(cx, "ruxtui-carousel-next");
        click(cx, "ruxtui-carousel-next");
        assert_eq!(current.get(), 2);
        assert_eq!(on_screen(cx), [2]);
        click(cx, "ruxtui-carousel-next");
        assert_eq!(current.get(), 2);
        click(cx, "ruxtui-carousel-previous");
        assert_eq!(on_screen(cx), [1]);
    }

    #[gpui::test]
    fn both_slides_show_while_it_moves(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, 3, 1);
        click(cx, "ruxtui-carousel-next");
        wait(cx, 30);
        assert!(cx.debug_bounds(SLIDES[0]).is_some());
        assert!(cx.debug_bounds(SLIDES[1]).is_some());
        assert_eq!(on_screen(cx), [1]);
    }

    #[gpui::test]
    fn several_slides_share_the_width(cx: &mut TestAppContext) {
        let (current, cx) = show(cx, 5, 3);
        assert_eq!(on_screen(cx), [0, 1, 2]);
        // The buttons take 28px and 12px at each side. A slide has a gap of 16px.
        let (width, height) = size_of(cx, SLIDES[0]);
        assert!((width - (320. + 16.) / 3.).abs() < 0.1, "{width}");
        assert_eq!(height, 100.);
        click(cx, "ruxtui-carousel-dot-2");
        assert_eq!(current.get(), 2);
        assert_eq!(on_screen(cx), [2, 3, 4]);
        assert!(cx.debug_bounds("ruxtui-carousel-dot-3").is_none());
    }

    #[gpui::test]
    fn the_arrows_work_and_the_focus_is_never_lost(cx: &mut TestAppContext) {
        let (current, cx) = show(cx, 3, 1);
        press(cx, "tab right");
        assert_eq!(current.get(), 1);
        assert_eq!(on_screen(cx), [1]);
        press(cx, "enter");
        assert_eq!(current.get(), 2, "the slide left and Next took the focus");
        press(cx, "enter");
        assert_eq!(current.get(), 1, "at the end, Previous took the focus");
        press(cx, "left left ctrl-right");
        assert_eq!(current.get(), 0);
        press(cx, "enter");
        assert_eq!(current.get(), 1);
    }

    #[gpui::test]
    fn without_enough_slides_there_is_nowhere_to_go(cx: &mut TestAppContext) {
        for count in [0, 2] {
            let (current, cx) = show(cx, count, 3);
            assert_eq!(on_screen(cx).len(), count);
            click(cx, "ruxtui-carousel-next");
            assert_eq!(current.get(), 0);
            assert!(cx.debug_bounds("ruxtui-carousel-dot-0").is_none());
        }
    }

    #[gpui::test]
    fn an_index_past_the_end_shows_the_last_slides(cx: &mut TestAppContext) {
        let (current, cx) = show(cx, 3, 1);
        current.set(9);
        cx.update(|window, _| window.refresh());
        assert_eq!(on_screen(cx), [2]);
    }

    #[test]
    #[should_panic(expected = "at least one slide")]
    fn zero_visible_slides_panic() {
        let _ = Carousel::new("carousel", "Photos").visible(0);
    }
}
