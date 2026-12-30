use std::{rc::Rc, sync::LazyLock};

use gpui::{
    App, CursorStyle, ElementId, IntoElement, ParentElement, Rems, RenderOnce, Role, SharedString,
    Styled, Toggled, Window, div, prelude::*, px, relative, rems, svg,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

/// Smallest side of a star that can be clicked, as WCAG AA asks for (24px).
const MIN_TARGET: f32 = 1.5;

/// Lucide only draws outlines.
static FILLED_STAR: LazyLock<String> = LazyLock::new(|| {
    String::from_utf8_lossy(IconName::Star.svg()).replacen(
        r#"fill="none""#,
        r#"fill="currentColor""#,
        1,
    )
});

type ChangeHandler = Rc<dyn Fn(&f32, &mut Window, &mut App)>;

/// Score shown as stars.
///
/// It is controlled: the caller keeps the value and updates it in
/// [`on_change`](Self::on_change). Without `on_change` it is read only, and screen
/// readers announce it as a picture, such as "Average: 4.5 of 5 stars".
///
/// The user picks whole stars, and the pointer previews them. Like in
/// [`RadioGroup`](super::RadioGroup), Tab stops once, and the arrows, Home and End
/// move through the stars and select them: Right and Down add a star, Left and Up
/// remove one.
///
/// ```
/// # use ruxtui::Rating;
/// Rating::new("score", "Your score")
///     .value(4.)
///     .on_change(|value, _window, _cx| println!("{value}"));
///
/// Rating::new("average", "Average").value(4.5);
/// ```
#[derive(IntoElement)]
pub struct Rating {
    id: ElementId,
    label: SharedString,
    value: f32,
    count: usize,
    size: ControlSize,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Rating {
    /// Creates a rating with five empty stars. Screen readers announce `label`. The
    /// `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: 0.,
            count: 5,
            size: ControlSize::default(),
            disabled: false,
            on_change: None,
        }
    }

    /// Sets how many stars are filled. A fraction fills part of a star, and 0 means
    /// that there is no score yet. Values outside the range are clamped.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// Sets the number of stars.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// Sets the size of the stars: 16px, 20px or 24px.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the number of stars the user selected, always a whole number.
    pub fn on_change(mut self, handler: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    fn star_size(&self) -> Rems {
        match self.size {
            ControlSize::Sm => rems(1.),
            ControlSize::Md => rems(1.25),
            ControlSize::Lg => rems(1.5),
        }
    }
}

/// Outline with its left part filled, so that shape tells the score as well as color.
fn star(index: usize, value: f32, size: Rems, cx: &App) -> impl IntoElement {
    let colors = &cx.theme().colors;
    let filled = (value - index as f32).clamp(0., 1.);
    div()
        .relative()
        .flex_none()
        .size(size)
        .when(filled < 1., |this| {
            this.child(
                Icon::new(IconName::Star)
                    .size(size)
                    .color(colors.muted_foreground),
            )
        })
        .when(filled > 0., |this| {
            this.child(
                div()
                    .debug_selector(move || format!("ruxtui-rating-fill-{index}"))
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(relative(filled))
                    .overflow_hidden()
                    .child(
                        svg()
                            .data(FILLED_STAR.as_bytes())
                            .flex_none()
                            .size(size)
                            .text_color(colors.primary),
                    ),
            )
        })
}

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.count;
        let size = self.star_size();
        // 0 / 0 is NaN, which `clamp` would let through.
        let value = if self.value.is_nan() {
            0.
        } else {
            self.value.clamp(0., count as f32)
        };
        let root = div()
            .id(self.id.clone())
            .flex()
            .flex_none()
            .items_center()
            .when(self.disabled, |this| this.opacity(0.5));

        let Some(on_change) = self.on_change else {
            let rounded = (value * 10.).round() / 10.;
            return root
                .role(Role::Image)
                .aria_label(format!("{}: {rounded} of {count} stars", self.label))
                .gap(space::XS * 0.5)
                .children((0..count).map(|index| star(index, value, size, cx)));
        };

        let preview = window.use_keyed_state((self.id.clone(), "preview"), cx, |_, _| None);
        let shown = preview
            .read(cx)
            .filter(|_| !self.disabled)
            .map_or(value, |index: usize| (index + 1) as f32);
        let handles = focus::roving(
            (0..count).map(|index| (self.id.clone(), index.to_string()).into()),
            (value.ceil() as usize).saturating_sub(1),
            window,
            cx,
        );
        let select = {
            let preview = preview.clone();
            Rc::new(move |index: usize, window: &mut Window, cx: &mut App| {
                // A pointer at rest must not hide what the keyboard selects.
                preview.update(cx, |preview, cx| {
                    *preview = None;
                    cx.notify();
                });
                let stars = (index + 1) as f32;
                if stars != value {
                    on_change(&stars, window, cx);
                }
            })
        };

        let stars: Vec<_> = handles
            .iter()
            .enumerate()
            .map(|(index, handle)| {
                let theme = cx.theme();
                let stars = index + 1;
                let unit = if stars == 1 { "star" } else { "stars" };
                let target = div()
                    .id(index)
                    .debug_selector(move || format!("ruxtui-rating-{stars}"))
                    .role(Role::RadioButton)
                    .aria_label(format!("{stars} {unit}"))
                    .aria_toggled(if stars as f32 == value {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .aria_position_in_set(stars)
                    .aria_size_of_set(count)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(rems((size.0 + space::XS.0).max(MIN_TARGET)))
                    .child(star(index, shown, size, cx));
                if self.disabled {
                    return target.cursor(CursorStyle::OperationNotAllowed);
                }
                let select = select.clone();
                let preview = preview.clone();
                focus::track(target, handle, cx)
                    .cursor_pointer()
                    .active(|style| style.top(px(1.)))
                    .when(focus::is_visible(handle, window), |this| {
                        this.child(focus::inner_ring(theme.colors.ring).rounded(theme.radius_sm()))
                    })
                    .on_hover(move |hovered, _, cx| {
                        preview.update(cx, |preview, cx| {
                            if *hovered {
                                *preview = Some(index);
                            } else if *preview == Some(index) {
                                // The next star may have set its own already.
                                *preview = None;
                            }
                            cx.notify();
                        });
                    })
                    .on_click(move |_, window, cx| select(index, window, cx))
            })
            .collect();

        root.role(Role::RadioGroup)
            .aria_label(self.label)
            .when(!self.disabled, |this| {
                this.on_key_down(move |event, window, cx| {
                    if let Some(index) = focus::rove(&handles, event, window, cx) {
                        select(index, window, cx);
                    }
                })
            })
            .children(stars)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, measure, press, size_of},
    };

    /// Every value the rating reported.
    type Changes = Rc<RefCell<Vec<f32>>>;

    const FILLS: [&str; 5] = [
        "ruxtui-rating-fill-0",
        "ruxtui-rating-fill-1",
        "ruxtui-rating-fill-2",
        "ruxtui-rating-fill-3",
        "ruxtui-rating-fill-4",
    ];

    /// Opens a rating that starts with `initial` stars and has a button after it.
    fn open(
        cx: &mut TestAppContext,
        initial: f32,
        disabled: bool,
    ) -> (Changes, &mut VisualTestContext) {
        let changes = Changes::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let value = log.borrow().last().copied().unwrap_or(initial);
            div()
                .child(
                    Rating::new("score", "Your score")
                        .value(value)
                        .disabled(disabled)
                        .on_change(move |value, window, _| {
                            log.borrow_mut().push(*value);
                            window.refresh();
                        }),
                )
                .child(Button::new("next", "Next"))
        });
        (changes, cx)
    }

    /// Filled width of all stars, in pixels.
    fn filled(cx: &mut VisualTestContext) -> f32 {
        FILLS
            .into_iter()
            .filter_map(|fill| cx.debug_bounds(fill))
            .map(|bounds| f32::from(bounds.size.width))
            .sum()
    }

    fn hover(cx: &mut VisualTestContext, selector: &'static str) {
        let center = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_mouse_move(center, None, Modifiers::default());
    }

    fn leave(cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(point(px(500.), px(500.)), None, Modifiers::default());
    }

    fn accessibility_tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility tree")
    }

    #[gpui::test]
    fn a_click_selects_once(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, 0., false);
        click(cx, "ruxtui-rating-4");
        click(cx, "ruxtui-rating-4");
        click(cx, "ruxtui-rating-2");
        assert_eq!(*changes.borrow(), [4., 2.]);
        leave(cx);
        assert_eq!(filled(cx), 2. * 20.);
    }

    #[gpui::test]
    fn arrows_select_and_wrap_around(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, 0., false);
        press(
            cx,
            "tab space right up left down end right home left ctrl-left a",
        );
        assert_eq!(*changes.borrow(), [1., 2., 1., 5., 1., 5., 1., 5.]);
    }

    #[gpui::test]
    fn tab_stops_once_at_the_value(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, 3., false);
        press(cx, "tab right tab right shift-tab left");
        assert_eq!(*changes.borrow(), [4., 3.]);
    }

    #[gpui::test]
    fn hover_previews_without_selecting(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, 3., false);
        for (star, width) in [
            ("ruxtui-rating-5", 100.),
            ("ruxtui-rating-4", 80.),
            ("ruxtui-rating-1", 20.),
            ("ruxtui-rating-2", 40.),
        ] {
            hover(cx, star);
            assert_eq!(filled(cx), width, "{star}");
        }
        leave(cx);
        assert_eq!(filled(cx), 60.);
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn the_keyboard_ends_the_preview(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, 3., false);
        hover(cx, "ruxtui-rating-5");
        press(cx, "tab left");
        assert_eq!(*changes.borrow(), [2.]);
        assert_eq!(filled(cx), 40.);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, 3., true);
        hover(cx, "ruxtui-rating-5");
        assert_eq!(filled(cx), 60.);
        click(cx, "ruxtui-rating-5");
        press(cx, "tab right");
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn announces_a_radio_group(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, 1., false);
        let tree = accessibility_tree(cx);
        for part in ["RadioGroup", "Your score", "\"1 star\"", "\"5 stars\""] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
        assert_eq!(tree.matches("\"RadioButton\"").count(), 5);
        assert_eq!(tree.matches("\"True\"").count(), 1, "{tree}");
    }

    #[gpui::test]
    fn without_a_handler_it_is_a_picture(cx: &mut TestAppContext) {
        let cx = draw(cx, || Rating::new("average", "Average").value(4.46));
        assert_eq!(size_of(cx, FILLS[3]).0, 20.);
        assert!((filled(cx) - 4.46 * 20.).abs() < 1.);
        assert!(cx.debug_bounds("ruxtui-rating-1").is_none());
        press(cx, "tab");
        assert!(cx.update(|window, cx| window.focused(cx).is_none()));
        let tree = accessibility_tree(cx);
        assert!(tree.contains("Average: 4.5 of 5 stars"), "{tree}");
        assert!(tree.contains("\"Image\""), "{tree}");
    }

    #[gpui::test]
    fn values_outside_the_range_are_clamped(cx: &mut TestAppContext) {
        for (value, width) in [(-1., 0.), (9., 60.), (f32::NAN, 0.)] {
            let cx = draw(cx, move || {
                Rating::new("average", "Average").count(3).value(value)
            });
            assert_eq!(filled(cx), width, "{value}");
        }
    }

    #[gpui::test]
    fn sizes_keep_a_target_of_at_least_24_pixels(cx: &mut TestAppContext) {
        for (size, star, target) in [
            (ControlSize::Sm, 16., 24.),
            (ControlSize::Md, 20., 24.),
            (ControlSize::Lg, 24., 28.),
        ] {
            let read_only = draw(cx, move || Rating::new("score", "Score").size(size));
            assert_eq!(measure(read_only), (5. * star + 4. * 2., star));
            let interactive = draw(cx, move || {
                Rating::new("score", "Score")
                    .size(size)
                    .on_change(|_, _, _| {})
            });
            assert_eq!(measure(interactive), (5. * target, target));
        }
    }

    #[gpui::test]
    fn gpui_can_draw_the_filled_star(cx: &mut TestAppContext) {
        assert!(FILLED_STAR.contains(r#"fill="currentColor""#));
        let renderer = cx.update(|cx| cx.svg_renderer());
        assert!(renderer.parse_svg(FILLED_STAR.as_bytes()).is_ok());
    }
}
