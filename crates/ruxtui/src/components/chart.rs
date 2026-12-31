use std::rc::Rc;

use gpui::{
    App, Bounds, Corners, ElementId, Entity, Hsla, IntoElement, ParentElement, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window, canvas, div, fill,
    point, prelude::*, px, relative, rems, size,
};

use super::focus;
use crate::{
    ActiveTheme, Theme,
    tokens::{TextToken as _, space, text},
};

mod parts;
mod pie;
mod scale;

pub use pie::PieChart;

use parts::{Active, Row, tooltip};
use scale::Scale;

const HEIGHT: Pixels = px(240.);
const MAX_BAR: f32 = 24.;
/// Part of the space of a category that the bars take.
const BAND: f32 = 0.7;
/// Space between marks that touch.
const GAP: f32 = 2.;
const LINE: Pixels = px(2.);
const DOT: f32 = 8.;
const MAX_LABELS: usize = 12;

/// Shape of the marks of a [`Chart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartKind {
    /// Compares amounts.
    #[default]
    Bar,
    /// Shows how something changes.
    Line,
    /// Like a line, with weight on the amount.
    Area,
}

/// One set of values of a [`Chart`].
///
/// ```
/// # use ruxtui::ChartSeries;
/// ChartSeries::new("Desktop", [186., 305., 237.]);
/// ```
#[derive(Clone, Debug)]
pub struct ChartSeries {
    name: SharedString,
    values: Vec<f64>,
    color: Option<Hsla>,
}

impl ChartSeries {
    /// Creates a series with one value for each category, in the same order. A
    /// [`f64::NAN`] leaves a hole.
    pub fn new(name: impl Into<SharedString>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: name.into(),
            values: values.into_iter().collect(),
            color: None,
        }
    }

    /// Sets the color. Otherwise it comes from the theme, by the place of the series.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    fn value(&self, category: usize) -> Option<f64> {
        let value = self.values.get(category).copied();
        value.filter(|value| value.is_finite())
    }
}

type Format = Rc<dyn Fn(f64) -> SharedString>;

/// Bars, lines or areas over a list of categories, such as months.
///
/// The pointer and the arrow keys show the values of a category. Screen readers announce
/// every value. The colors come from [`ThemeColors::charts`](crate::ThemeColors::charts),
/// which has five: group what goes past that.
///
/// It fills the width of its container. [`Styled`] methods adjust it, and `.h(...)` sets
/// the height of the whole chart.
///
/// ```
/// # use ruxtui::{Chart, ChartKind, ChartSeries};
/// Chart::new("visitors", "Visitors by month", ["January", "February", "March"])
///     .kind(ChartKind::Line)
///     .series(ChartSeries::new("Desktop", [186., 305., 237.]))
///     .series(ChartSeries::new("Mobile", [80., 200., 120.]));
/// ```
#[derive(IntoElement)]
pub struct Chart {
    id: ElementId,
    label: SharedString,
    categories: Vec<SharedString>,
    series: Vec<ChartSeries>,
    kind: ChartKind,
    stacked: bool,
    format: Format,
    style: StyleRefinement,
}

impl Chart {
    /// Creates a bar chart without series. Screen readers announce `label`. The `id` must
    /// be unique in the window.
    pub fn new<T: Into<SharedString>>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        categories: impl IntoIterator<Item = T>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            categories: categories.into_iter().map(Into::into).collect(),
            series: Vec::new(),
            kind: ChartKind::default(),
            stacked: false,
            format: Rc::new(scale::format),
            style: StyleRefinement::default(),
        }
    }

    /// Adds a series. With more than one, a legend names them.
    pub fn series(mut self, series: ChartSeries) -> Self {
        self.series.push(series);
        self
    }

    /// Sets the shape of the marks.
    pub fn kind(mut self, kind: ChartKind) -> Self {
        self.kind = kind;
        self
    }

    /// Puts the bars or the areas on top of each other, to show the total. Lines do not
    /// stack.
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    /// Changes how values are written, for example to add a currency.
    pub fn format<T: Into<SharedString>>(mut self, format: impl Fn(f64) -> T + 'static) -> Self {
        self.format = Rc::new(move |value| format(value).into());
        self
    }

    fn is_stacked(&self) -> bool {
        self.stacked && self.kind != ChartKind::Line
    }

    /// Where the mark of a value starts and ends, for each series and category.
    fn spans(&self) -> Vec<Vec<Option<(f64, f64)>>> {
        let stacked = self.is_stacked();
        // What is below zero has a stack of its own.
        let mut stacks = vec![(0., 0.); self.categories.len()];
        let series = self.series.iter();
        series
            .map(|series| {
                let categories = stacks.iter_mut().enumerate();
                categories
                    .map(|(category, (above, below))| {
                        let value = series.value(category)?;
                        if !stacked {
                            return Some((0., value));
                        }
                        let stack = if value < 0. { below } else { above };
                        let start = *stack;
                        *stack += value;
                        Some((start, *stack))
                    })
                    .collect()
            })
            .collect()
    }

    fn rows(&self, category: usize, theme: &Theme) -> Vec<Row> {
        let series = self.series.iter().enumerate();
        series
            .filter_map(|(index, series)| {
                Some(Row {
                    color: series.color.unwrap_or_else(|| theme.chart_color(index)),
                    name: series.name.clone(),
                    value: (self.format)(series.value(category)?),
                })
            })
            .collect()
    }

    fn describe(&self, theme: &Theme) -> String {
        let categories = self.categories.iter().enumerate();
        categories
            .map(|(index, name)| parts::sentence(name, &self.rows(index, theme)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Styled for Chart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the canvas paints.
struct Marks {
    kind: ChartKind,
    stacked: bool,
    scale: Scale,
    spans: Vec<Vec<Option<(f64, f64)>>>,
    colors: Vec<Hsla>,
    active: Option<usize>,
    grid: Hsla,
    axis: Hsla,
    surface: Hsla,
}

impl Marks {
    fn y(&self, value: f64, plot: Bounds<Pixels>) -> Pixels {
        plot.bottom() - plot.size.height * self.scale.part(value)
    }

    fn paint(&self, plot: Bounds<Pixels>, categories: usize, window: &mut Window) {
        for tick in self.scale.ticks() {
            let line = Bounds::new(
                point(plot.left(), self.y(tick, plot).round()),
                size(plot.size.width, px(1.)),
            );
            let color = if tick == 0. { self.axis } else { self.grid };
            window.paint_quad(fill(line, color));
        }
        if categories == 0 {
            return;
        }
        let band = plot.size.width / categories as f32;
        let center = |category: usize| plot.left() + band * (category as f32 + 0.5);
        if self.kind == ChartKind::Bar {
            return self.paint_bars(plot, band, window);
        }
        if let Some(active) = self.active {
            let line = Bounds::new(
                point(center(active), plot.top()),
                size(px(1.), plot.size.height),
            );
            window.paint_quad(fill(line, self.axis));
        }
        for (spans, color) in self.spans.iter().zip(&self.colors) {
            let points: Vec<_> = spans
                .iter()
                .enumerate()
                .map(|(category, span)| {
                    let (start, end) = (*span)?;
                    let x = center(category);
                    Some((point(x, self.y(start, plot)), point(x, self.y(end, plot))))
                })
                .collect();
            for run in points.split(Option::is_none) {
                let run: Vec<_> = run.iter().flatten().copied().collect();
                self.paint_run(&run, *color, window);
            }
            if let Some(Some((_, end))) = self.active.and_then(|active| points.get(active)) {
                self.paint_dot(*end, *color, window);
            }
        }
    }

    /// A line without holes, with the area under it.
    fn paint_run(&self, run: &[(Point<Pixels>, Point<Pixels>)], color: Hsla, window: &mut Window) {
        match run {
            [] => return,
            // A line needs two points.
            [(_, end)] => return self.paint_dot(*end, color, window),
            _ => {}
        }
        if self.kind == ChartKind::Area {
            let mut area = PathBuilder::fill();
            let top = run.iter().map(|(_, end)| *end);
            let bottom = run.iter().rev().map(|(start, _)| *start);
            area.add_polygon(&top.chain(bottom).collect::<Vec<_>>(), true);
            if let Ok(area) = area.build() {
                window.paint_path(area, color.opacity(0.15));
            }
        }
        let mut line = PathBuilder::stroke(LINE);
        line.move_to(run[0].1);
        for (_, end) in &run[1..] {
            line.line_to(*end);
        }
        if let Ok(line) = line.build() {
            window.paint_path(line, color);
        }
    }

    fn paint_dot(&self, center: Point<Pixels>, color: Hsla, window: &mut Window) {
        // The ring keeps it apart from the line under it.
        for (side, color) in [(DOT + 2. * GAP, self.surface), (DOT, color)] {
            let dot = Bounds::centered_at(center, size(px(side), px(side)));
            window.paint_quad(fill(dot, color).corner_radii(px(side / 2.)));
        }
    }

    fn paint_bars(&self, plot: Bounds<Pixels>, band: Pixels, window: &mut Window) {
        let side_by_side = if self.stacked { 1 } else { self.spans.len() };
        let gaps = GAP * side_by_side.saturating_sub(1) as f32;
        let width = ((f32::from(band) * BAND - gaps) / side_by_side.max(1) as f32)
            .clamp(1., MAX_BAR)
            .round();
        let group = width * side_by_side as f32 + gaps;
        for (series, (spans, color)) in self.spans.iter().zip(&self.colors).enumerate() {
            let place = if self.stacked { 0 } else { series };
            for (category, span) in spans.iter().enumerate() {
                let Some((start, end)) = *span else { continue };
                let middle = plot.left() + band * (category as f32 + 0.5);
                let left = middle - px(group / 2. - (width + GAP) * place as f32);
                let (from, to) = (self.y(start, plot), self.y(end, plot));
                let (mut top, mut bottom) = (from.min(to), from.max(to));
                // The bar at the end of the stack is the one with round corners.
                let is_last = !self.stacked
                    || self.spans[series + 1..].iter().all(|spans| {
                        spans[category].is_none_or(|(start, next)| {
                            next == start || (next < start) != (end < 0.)
                        })
                    });
                if !is_last && bottom - top > px(GAP) {
                    if end < 0. {
                        bottom -= px(GAP);
                    } else {
                        top += px(GAP);
                    }
                }
                let round = if is_last {
                    px(4.).min(bottom - top)
                } else {
                    px(0.)
                };
                let (above, below) = if end < 0. {
                    (px(0.), round)
                } else {
                    (round, px(0.))
                };
                let dimmed = self.active.is_some_and(|active| active != category);
                let color = if dimmed { color.opacity(0.5) } else { *color };
                let bar = Bounds::from_corners(
                    point(left.round(), top),
                    point(left.round() + px(width), bottom),
                );
                window.paint_quad(fill(bar, color).corner_radii(Corners {
                    top_left: above,
                    top_right: above,
                    bottom_left: below,
                    bottom_right: below,
                }));
            }
        }
    }
}

/// One invisible area over each category, wider than its marks.
fn targets(count: usize, active: &Entity<Active>) -> impl IntoElement {
    div()
        .absolute()
        .size_full()
        .flex()
        .children((0..count).map(|category| {
            let active = active.clone();
            div()
                .id(category)
                .debug_selector(move || format!("ruxtui-chart-target-{category}"))
                .flex_1()
                .h_full()
                .on_hover(move |hovered, _, cx| Active::hover(&active, category, *hovered, cx))
        }))
}

impl RenderOnce for Chart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = focus::is_visible(&focus, window);
        let state =
            window.use_keyed_state((self.id.clone(), "active"), cx, |_, _| Active::default());
        let count = self.categories.len();
        let active = state.read(cx).get(count, focus.is_focused(window));

        let theme = cx.theme();
        let colors = &theme.colors;
        let spans = self.spans();
        let ends = spans
            .iter()
            .flatten()
            .flatten()
            .flat_map(|(start, end)| [*start, *end]);
        let scale = Scale::around(ends);
        let series_colors: Vec<_> = self
            .series
            .iter()
            .enumerate()
            .map(|(index, series)| series.color.unwrap_or_else(|| theme.chart_color(index)))
            .collect();
        let legend = (self.series.len() > 1).then(|| {
            let names = self.series.iter().map(|series| series.name.clone());
            parts::legend(series_colors.iter().copied().zip(names), theme)
        });
        let readout = active.map(|active| {
            let title = self.categories[active].clone();
            let rows = self.rows(active, theme);
            let part = (active as f32 + 0.5) / count as f32;
            (
                parts::sentence(&title, &rows),
                tooltip(title, rows, cx),
                part,
            )
        });
        let announcement = readout
            .as_ref()
            .map(|(sentence, ..)| sentence.clone())
            .unwrap_or_default();
        let ticks: Vec<_> = scale.ticks().collect();
        let tick_labels = ticks.iter().rev().map(|tick| (self.format)(*tick));
        let half_line = text::XS.line_height / 2.;
        let step = count.div_ceil(MAX_LABELS).max(1);
        let description = self.describe(theme);

        let marks = Marks {
            kind: self.kind,
            stacked: self.is_stacked(),
            scale,
            spans,
            colors: series_colors,
            active,
            grid: colors.border,
            axis: colors.ring,
            surface: colors.background,
        };
        let plot = div()
            .debug_selector(|| "ruxtui-chart-plot".into())
            .relative()
            .flex_1()
            .min_w_0()
            .my(half_line)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| marks.paint(bounds, count, window),
                )
                .absolute()
                .size_full(),
            )
            .child(targets(count, &state))
            .children(readout.map(|(_, tooltip, part)| {
                // It opens to the side with more room, away from the marks it tells about.
                let holder = div().absolute().top_0().px(space::MD).child(tooltip);
                if part > 0.5 {
                    holder.right(relative(1. - part))
                } else {
                    holder.left(relative(part))
                }
            }));

        let ring = colors.ring.opacity(0.5);
        let radius = theme.radius;
        let mut chart = div()
            .id(self.id)
            .role(Role::Figure)
            .aria_label(self.label)
            .aria_description(description)
            .relative()
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .h(HEIGHT)
            .text_token(text::XS)
            .text_color(colors.muted_foreground);
        chart.style().refine(&self.style);
        focus::track(chart, &focus, cx)
            .on_key_down(Active::keys(&state, count))
            .when(focus_visible, |this| this.child(focus::ring(ring, radius)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(space::SM)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .justify_between()
                            .items_end()
                            // The row of the categories goes under it.
                            .pb(text::XS.line_height)
                            .children(tick_labels.map(|label| {
                                div()
                                    .debug_selector(|| "ruxtui-chart-tick".into())
                                    .child(label)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(plot)
                            .child(
                                div()
                                    .flex()
                                    .children(self.categories.into_iter().enumerate().map(
                                        |(index, name)| {
                                            let shown = (index % step == 0).then_some(name);
                                            div()
                                                .flex()
                                                .flex_1()
                                                .w(rems(0.))
                                                .h(text::XS.line_height)
                                                .justify_center()
                                                .whitespace_nowrap()
                                                .children(
                                                    shown.map(|name| div().flex_none().child(name)),
                                                )
                                        },
                                    )),
                            ),
                    ),
            )
            .children(legend)
            .child(parts::announcer(announcement))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{draw, measure, press, size_of};

    const TOOLTIP: &str = "ruxtui-chart-tooltip";

    fn chart(kind: ChartKind) -> Chart {
        Chart::new("chart", "Visitors", ["Jan", "Feb", "Mar", "Apr"])
            .kind(kind)
            .series(ChartSeries::new("Desktop", [10., -20., 30., 5.]))
            .series(ChartSeries::new("Mobile", [5., f64::NAN, -10.]).color(gpui::red()))
    }

    fn open(
        cx: &mut TestAppContext,
        build: impl Fn() -> Chart + 'static,
    ) -> &mut VisualTestContext {
        draw(cx, move || div().w(px(400.)).child(build()))
    }

    #[gpui::test]
    fn every_kind_draws_holes_and_negative_values(cx: &mut TestAppContext) {
        for kind in [ChartKind::Bar, ChartKind::Line, ChartKind::Area] {
            for stacked in [false, true] {
                let cx = open(cx, move || chart(kind).stacked(stacked));
                assert_eq!(measure(cx), (400., 240.));
                press(cx, "tab right");
                assert!(cx.debug_bounds(TOOLTIP).is_some(), "{kind:?}");
            }
        }
    }

    #[gpui::test]
    fn draws_without_data(cx: &mut TestAppContext) {
        for kind in [ChartKind::Bar, ChartKind::Line] {
            let cx = open(cx, move || {
                Chart::new("chart", "Empty", Vec::<SharedString>::new())
                    .kind(kind)
                    .series(ChartSeries::new("None", []))
                    .h(px(100.))
            });
            assert_eq!(measure(cx).1, 100.);
            press(cx, "tab right");
            assert!(cx.debug_bounds(TOOLTIP).is_none());
        }
    }

    #[test]
    fn stacks_each_side_of_zero_apart() {
        let spans = chart(ChartKind::Bar).stacked(true).spans();
        assert_eq!(spans[0][0], Some((0., 10.)));
        assert_eq!(spans[1], [Some((10., 15.)), None, Some((0., -10.)), None]);
        let lines = chart(ChartKind::Line).stacked(true).spans();
        assert_eq!(lines[1][0], Some((0., 5.)), "lines do not stack");
    }

    #[test]
    fn describes_every_value() {
        let text = chart(ChartKind::Bar)
            .format(|value| format!("{value} k"))
            .describe(&Theme::light());
        assert_eq!(
            text,
            "Jan: Desktop 10 k, Mobile 5 k\nFeb: Desktop -20 k\n\
             Mar: Desktop 30 k, Mobile -10 k\nApr: Desktop 5 k"
        );
    }

    #[gpui::test]
    fn the_pointer_shows_the_values_of_a_category(cx: &mut TestAppContext) {
        let cx = open(cx, || chart(ChartKind::Line));
        let plot = cx.debug_bounds("ruxtui-chart-plot").unwrap();
        for (target, on_the_left) in [
            ("ruxtui-chart-target-0", false),
            ("ruxtui-chart-target-3", true),
        ] {
            let target = cx.debug_bounds(target).unwrap().center();
            cx.simulate_mouse_move(target, None, Modifiers::default());
            let tooltip = cx.debug_bounds(TOOLTIP).expect("shown");
            assert_eq!(tooltip.right() < target.x, on_the_left);
            assert!(tooltip.left() >= plot.left() && tooltip.right() <= plot.right());
        }
        cx.simulate_mouse_move(point(px(700.), px(500.)), None, Modifiers::default());
        assert!(cx.debug_bounds(TOOLTIP).is_none());
    }

    #[gpui::test]
    fn the_keys_go_through_the_categories(cx: &mut TestAppContext) {
        let cx = open(cx, || chart(ChartKind::Bar));
        let at = |cx: &mut VisualTestContext| cx.debug_bounds(TOOLTIP).map(|bounds| bounds.left());
        press(cx, "tab right");
        let first = at(cx).unwrap();
        press(cx, "right");
        assert!(at(cx).unwrap() > first);
        press(cx, "left left");
        assert_eq!(at(cx), Some(first), "stops at the first");
        press(cx, "end home");
        assert_eq!(at(cx), Some(first));
        press(cx, "escape");
        assert_eq!(at(cx), None);
    }

    #[gpui::test]
    fn the_last_number_lines_up_with_the_axis(cx: &mut TestAppContext) {
        let cx = open(cx, || chart(ChartKind::Bar));
        let plot = cx.debug_bounds("ruxtui-chart-plot").unwrap();
        let tick = cx.debug_bounds("ruxtui-chart-tick").unwrap();
        assert_eq!(tick.center().y, plot.bottom());
    }

    #[gpui::test]
    fn a_legend_names_two_or_more_series(cx: &mut TestAppContext) {
        const LEGEND: &str = "ruxtui-chart-legend";
        let cx = open(cx, || chart(ChartKind::Bar));
        assert_eq!(size_of(cx, LEGEND).1, 16.);
        let cx = open(cx, || {
            Chart::new("chart", "One", ["A"]).series(ChartSeries::new("Only", [1.]))
        });
        assert!(cx.debug_bounds(LEGEND).is_none());
    }
}
