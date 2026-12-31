//! What the kinds of chart share: the highlighted value, the legend and the tooltip.

use gpui::{
    App, Div, Entity, Hsla, IntoElement, KeyDownEvent, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px, rems,
};

use super::super::{LiveRegion, overlay};
use crate::{
    ActiveTheme, Theme,
    tokens::{TextToken as _, space, text, weight},
};

/// Which value the user is looking at.
#[derive(Default)]
pub(super) struct Active {
    hovered: Option<usize>,
    /// Chosen with the keyboard, which counts while the chart has the focus.
    picked: Option<usize>,
}

impl Active {
    pub fn get(&self, count: usize, focused: bool) -> Option<usize> {
        let picked = self.picked.filter(|_| focused);
        self.hovered.or(picked).filter(|index| *index < count)
    }

    pub fn hover(state: &Entity<Self>, index: usize, hovered: bool, cx: &mut App) {
        state.update(cx, |state, cx| {
            // The next one can be entered before this one is left.
            if hovered {
                state.hovered = Some(index);
            } else if state.hovered == Some(index) {
                state.hovered = None;
            }
            cx.notify();
        });
    }

    pub fn set_hovered(state: &Entity<Self>, hovered: Option<usize>, cx: &mut App) {
        if state.read(cx).hovered != hovered {
            state.update(cx, |state, cx| {
                state.hovered = hovered;
                cx.notify();
            });
        }
    }

    /// The arrows, Home and End go through the values, and Escape lets go of them.
    pub fn keys(
        state: &Entity<Self>,
        count: usize,
    ) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let state = state.clone();
        move |event, _, cx| {
            if event.keystroke.modifiers.modified() || count == 0 {
                return;
            }
            let last = count - 1;
            let picked = state.read(cx).picked.map(|index| index.min(last));
            let next = match event.keystroke.key.as_str() {
                "right" | "down" => Some(picked.map_or(0, |index| (index + 1).min(last))),
                "left" | "up" => Some(picked.map_or(last, |index| index.saturating_sub(1))),
                "home" => Some(0),
                "end" => Some(last),
                "escape" if picked.is_some() => None,
                _ => return,
            };
            cx.stop_propagation();
            state.update(cx, |state, cx| {
                state.picked = next;
                cx.notify();
            });
        }
    }
}

/// Value of one series.
pub(super) struct Row {
    pub color: Hsla,
    pub name: SharedString,
    pub value: SharedString,
}

pub(super) fn sentence(title: &str, rows: &[Row]) -> String {
    let values = rows.iter().map(|row| format!("{} {}", row.name, row.value));
    format!("{title}: {}", values.collect::<Vec<_>>().join(", "))
}

/// Tells screen readers what the tooltip shows.
pub(super) fn announcer(text: String) -> impl IntoElement {
    LiveRegion::around("value", text, div().absolute())
}

fn swatch(color: Hsla) -> Div {
    div().flex_none().size(rems(0.5)).rounded(px(2.)).bg(color)
}

pub(super) fn legend(series: impl IntoIterator<Item = (Hsla, SharedString)>, theme: &Theme) -> Div {
    div()
        .debug_selector(|| "ruxtui-chart-legend".into())
        .flex()
        .flex_none()
        .flex_wrap()
        .justify_center()
        .gap_x(space::LG)
        .gap_y(space::XS)
        .text_color(theme.colors.foreground)
        .children(series.into_iter().map(|(color, name)| {
            div()
                .flex()
                .items_center()
                .gap(rems(0.375))
                .child(swatch(color))
                .child(name)
        }))
}

pub(super) fn tooltip(title: SharedString, rows: Vec<Row>, cx: &App) -> Div {
    let colors = &cx.theme().colors;
    let (strong, soft) = (colors.popover_foreground, colors.muted_foreground);
    overlay::panel(cx)
        .debug_selector(|| "ruxtui-chart-tooltip".into())
        .gap(space::XS)
        .min_w(rems(8.))
        .px(rems(0.625))
        .py(rems(0.375))
        .text_token(text::XS)
        .whitespace_nowrap()
        .child(div().font_weight(weight::MEDIUM).child(title))
        .children(rows.into_iter().map(|row| {
            div()
                .flex()
                .items_center()
                .gap(space::SM)
                .child(swatch(row.color))
                .child(div().flex_1().text_color(soft).child(row.name))
                .child(
                    div()
                        .pl(space::SM)
                        .font_weight(weight::MEDIUM)
                        .text_color(strong)
                        .child(row.value),
                )
        }))
}
