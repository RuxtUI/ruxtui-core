use std::{f32::consts::TAU, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, ElementId, HitboxBehavior, Hsla, IntoElement, MouseMoveEvent,
    ParentElement, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StyleRefinement,
    Styled, Window, canvas, div, point, prelude::*, px, relative,
};

use super::{
    Format, GAP,
    parts::{self, Active, Row, tooltip},
    scale,
};
use crate::{
    ActiveTheme,
    components::focus,
    tokens::{TextToken as _, space, text},
};

const SIDE: Pixels = px(200.);
/// Size of the hole of a ring, as a part of the radius.
const HOLE: f32 = 0.6;

/// Circle that shows how a whole is divided.
///
/// The legend has the share of each part, and the pointer and the arrow keys show the
/// amounts. It takes up to five parts with the colors of the theme: put the rest together
/// in one called "Other". To compare amounts, [`Chart`](super::Chart) is easier to read.
///
/// ```
/// # use ruxtui::PieChart;
/// PieChart::new("browsers", "Visitors by browser")
///     .slice("Chrome", 275.)
///     .slice("Safari", 200.)
///     .slice("Other", 90.);
/// ```
#[derive(IntoElement)]
pub struct PieChart {
    id: ElementId,
    label: SharedString,
    slices: Vec<(SharedString, f64)>,
    colors: Vec<Hsla>,
    ring: bool,
    center: Option<AnyElement>,
    format: Format,
    style: StyleRefinement,
}

impl PieChart {
    /// Creates a chart without parts. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            slices: Vec::new(),
            colors: Vec::new(),
            ring: false,
            center: None,
            format: Rc::new(scale::format),
            style: StyleRefinement::default(),
        }
    }

    /// Adds a part. Only amounts above zero have a place in the circle.
    pub fn slice(mut self, name: impl Into<SharedString>, amount: f64) -> Self {
        let amount = if amount.is_finite() { amount } else { 0. };
        self.slices.push((name.into(), amount.max(0.)));
        self
    }

    /// Replaces the colors of the theme, in the order of the parts.
    pub fn colors<C: Into<Hsla>>(mut self, colors: impl IntoIterator<Item = C>) -> Self {
        self.colors = colors.into_iter().map(Into::into).collect();
        self
    }

    /// Draws a ring instead of a full circle.
    pub fn ring(mut self, ring: bool) -> Self {
        self.ring = ring;
        self
    }

    /// Shows something in the middle, such as the total, and draws a ring around it.
    pub fn center(mut self, element: impl IntoElement) -> Self {
        self.ring = true;
        self.center = Some(element.into_any_element());
        self
    }

    /// Changes how amounts are written, for example to add a currency.
    pub fn format<T: Into<SharedString>>(mut self, format: impl Fn(f64) -> T + 'static) -> Self {
        self.format = Rc::new(move |value| format(value).into());
        self
    }

    /// Where each part starts and ends, from 0 to 1.
    fn parts(&self) -> Vec<(f32, f32)> {
        let total: f64 = self.slices.iter().map(|(_, amount)| amount).sum();
        let mut end = 0.;
        let amounts = self.slices.iter().map(|(_, amount)| *amount);
        amounts
            .map(|amount| {
                let start = end;
                end += if total > 0. { amount / total } else { 0. };
                (start as f32, end as f32)
            })
            .collect()
    }
}

impl Styled for PieChart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn percent((start, end): (f32, f32)) -> SharedString {
    format!("{:.0}%", (end - start) * 100.).into()
}

/// A point at `part` of the way around, clockwise from the top.
fn around(center: Point<Pixels>, radius: f32, part: f32) -> Point<Pixels> {
    let (sin, cos) = (part * TAU).sin_cos();
    point(center.x + px(radius * sin), center.y - px(radius * cos))
}

/// Outline of a part, a little apart from the ones beside it.
fn outline(
    center: Point<Pixels>,
    (inner, outer): (f32, f32),
    (start, end): (f32, f32),
) -> Vec<Point<Pixels>> {
    let is_whole = end - start > 0.9999;
    let arc = |radius: f32| {
        let gap = if is_whole {
            0.
        } else {
            GAP / 2. / radius / TAU
        };
        let (from, to) = (start + gap, (end - gap).max(start + gap));
        let steps = ((to - from) * 180.).ceil().max(1.) as usize;
        (0..=steps).map(move |step| {
            around(
                center,
                radius,
                from + (to - from) * step as f32 / steps as f32,
            )
        })
    };
    let mut points: Vec<_> = arc(outer).collect();
    if inner > 0. {
        points.extend(arc(inner).rev());
    } else if !is_whole {
        // Moves the tip away from the center, for the same space all the way.
        let half = (end - start) * TAU / 2.;
        let tip = (GAP / 2. / half.sin().max(0.05)).min(outer / 2.);
        points.push(around(center, tip, (start + end) / 2.));
    }
    points
}

/// The part under the pointer.
fn hit(
    position: Point<Pixels>,
    circle: Bounds<Pixels>,
    hole: f32,
    parts: &[(f32, f32)],
) -> Option<usize> {
    let away = position - circle.center();
    let (x, y) = (f32::from(away.x), f32::from(away.y));
    let distance = x.hypot(y) / (f32::from(circle.size.width) / 2.);
    if !(hole..=1.).contains(&distance) {
        return None;
    }
    let place = x.atan2(-y).rem_euclid(TAU) / TAU;
    parts
        .iter()
        .position(|(start, end)| (*start..*end).contains(&place))
}

impl RenderOnce for PieChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = focus::is_visible(&focus, window);
        let state =
            window.use_keyed_state((self.id.clone(), "active"), cx, |_, _| Active::default());
        let count = self.slices.len();
        let active = state.read(cx).get(count, focus.is_focused(window));
        let parts = self.parts();
        let hole = if self.ring { HOLE } else { 0. };

        let theme = cx.theme();
        let colors: Vec<_> = (0..count)
            .map(|index| {
                let color = self.colors.get(index).copied();
                color.unwrap_or_else(|| theme.chart_color(index))
            })
            .collect();
        let row = |index: usize| {
            let (name, amount) = &self.slices[index];
            Row {
                color: colors[index],
                name: name.clone(),
                value: (self.format)(*amount),
            }
        };
        let sentence = |index: usize| {
            let row = row(index);
            format!("{}: {}, {}", row.name, row.value, percent(parts[index]))
        };
        let description = (0..count).map(sentence).collect::<Vec<_>>().join("\n");
        let announcement = active.map(sentence).unwrap_or_default();
        let legend =
            parts::legend(
                colors.iter().copied().zip((0..count).map(|index| {
                    format!("{} {}", self.slices[index].0, percent(parts[index])).into()
                })),
                theme,
            );
        let readout = active.map(|index| {
            let (start, end) = parts[index];
            let unit = Bounds::centered_at(point(px(0.5), px(0.5)), gpui::size(px(1.), px(1.)));
            let place = around(unit.center(), (hole + 1.) / 4., (start + end) / 2.);
            let row = row(index);
            let title = row.name.clone();
            (
                tooltip(
                    title,
                    vec![Row {
                        name: percent(parts[index]),
                        ..row
                    }],
                    cx,
                ),
                place,
            )
        });

        let (paint_parts, hover) = (parts.clone(), state.clone());
        let circle = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let outer = f32::from(bounds.size.width) / 2.;
                for (index, part) in paint_parts.iter().enumerate() {
                    if part.1 <= part.0 {
                        continue;
                    }
                    let radii = (outer * hole, outer);
                    let mut path = PathBuilder::fill();
                    path.add_polygon(&outline(bounds.center(), radii, *part), true);
                    let dimmed = active.is_some_and(|active| active != index);
                    let color = colors[index];
                    if let Ok(path) = path.build() {
                        window.paint_path(path, if dimmed { color.opacity(0.5) } else { color });
                    }
                }
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase.bubble() {
                        let visible = hitbox.is_hovered(window);
                        let hit = visible
                            .then(|| hit(event.position, bounds, hole, &paint_parts))
                            .flatten();
                        Active::set_hovered(&hover, hit, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();

        let ring = theme.colors.ring.opacity(0.5);
        let radius = theme.radius;
        let mut chart = div()
            .id(self.id)
            .role(Role::Figure)
            .aria_label(self.label)
            .aria_description(description)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::LG)
            .w_full()
            .text_token(text::XS)
            .text_color(theme.colors.foreground);
        chart.style().refine(&self.style);
        focus::track(chart, &focus, cx)
            .on_key_down(Active::keys(&state, count))
            .when(focus_visible, |this| this.child(focus::ring(ring, radius)))
            .child(
                div()
                    .debug_selector(|| "ruxtui-pie-chart".into())
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(SIDE)
                    .child(circle)
                    .children(self.center)
                    .children(readout.map(|(tooltip, place)| {
                        div()
                            .absolute()
                            .left(relative(place.x.into()))
                            .top(relative(place.y.into()))
                            .child(tooltip)
                    })),
            )
            .child(legend)
            .child(parts::announcer(announcement))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, size};

    use super::*;
    use crate::components::testing::{draw, press, size_of};

    const TOOLTIP: &str = "ruxtui-chart-tooltip";

    fn pie() -> PieChart {
        PieChart::new("pie", "Visitors")
            .slice("Chrome", 50.)
            .slice("Safari", 25.)
            .slice("None", -3.)
            .slice("Other", 25.)
    }

    #[test]
    fn the_parts_fill_the_circle() {
        assert_eq!(
            pie().parts(),
            [(0., 0.5), (0.5, 0.75), (0.75, 0.75), (0.75, 1.)]
        );
        let empty = PieChart::new("pie", "Empty").slice("None", f64::NAN);
        assert_eq!(empty.parts(), [(0., 0.)]);
        assert_eq!(percent((0.5, 0.75)), "25%");
    }

    #[test]
    fn finds_the_part_under_the_pointer() {
        let circle = Bounds::new(point(px(0.), px(0.)), size(px(200.), px(200.)));
        let parts = pie().parts();
        let hit = |x: f32, y: f32, hole| hit(point(px(x), px(y)), circle, hole, &parts);
        assert_eq!(hit(190., 100., 0.), Some(0));
        assert_eq!(hit(60., 140., 0.), Some(1));
        assert_eq!(hit(60., 60., 0.), Some(3));
        assert_eq!(hit(60., 60., HOLE), None, "in the hole");
        assert_eq!(hit(5., 5., 0.), None, "out of the circle");
    }

    #[test]
    fn a_part_keeps_inside_the_circle() {
        let center = point(px(100.), px(100.));
        for part in [(0., 1.), (0., 0.001), (0.2, 0.7), (0.4, 0.45)] {
            for inner in [0., 60.] {
                let points = outline(center, (inner, 100.), part);
                assert!(points.len() >= 3);
                assert!(points.iter().all(|at| {
                    let away = *at - center;
                    f32::from(away.x).hypot(away.y.into()) <= 100.01
                }));
            }
        }
    }

    #[gpui::test]
    fn the_pointer_and_the_keys_show_the_amounts(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .w(px(300.))
                .child(pie().center("100").colors([gpui::red()]))
        });
        assert_eq!(size_of(cx, "ruxtui-pie-chart"), (200., 200.));
        let circle = cx.debug_bounds("ruxtui-pie-chart").unwrap();
        let right = point(circle.right() - px(10.), circle.center().y);
        cx.simulate_mouse_move(right, None, Modifiers::default());
        assert!(cx.debug_bounds(TOOLTIP).is_some());
        cx.simulate_mouse_move(circle.center(), None, Modifiers::default());
        assert!(cx.debug_bounds(TOOLTIP).is_none(), "the hole");
        press(cx, "tab end");
        assert!(cx.debug_bounds(TOOLTIP).is_some());
        press(cx, "escape");
        assert!(cx.debug_bounds(TOOLTIP).is_none());
    }

    #[gpui::test]
    fn writes_amounts_as_asked(cx: &mut TestAppContext) {
        draw(cx, || {
            pie().ring(true).format(|amount| format!("$ {amount}"))
        });
        let chart = pie().format(|amount| format!("$ {amount}"));
        assert_eq!((chart.format)(5.), "$ 5");
    }
}
