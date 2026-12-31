use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, px, rems,
};

use super::{focus, on_off::OnOff};
use crate::{ActiveTheme, tokens::space};

const RADIUS: f32 = 8.;

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// List that picks one option and shows all of them.
///
/// It is controlled, like [`Select`](super::Select): the caller keeps the index of
/// the selected option and updates it in [`on_change`](Self::on_change).
///
/// Tab stops once in the group. The arrows, Home and End move through the options
/// and select them.
///
/// ```
/// # use ruxtui::RadioGroup;
/// RadioGroup::new("visibility", "Visibility")
///     .options(["Private", "Team", "Public"])
///     .selected(Some(0))
///     .on_change(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: Option<usize>,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl RadioGroup {
    /// Creates an empty group. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: Vec::new(),
            selected: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the options, in the order they appear.
    pub fn options(mut self, options: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.options = options.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the index of the selected option.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the index of the option the user selected.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

pub(super) fn indicator(checked: bool, focus_visible: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let (fill, border) = if checked {
        (colors.primary, colors.primary)
    } else {
        (theme.control_fill(), colors.input)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rems(1.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(if focus_visible { colors.ring } else { border })
        .bg(fill)
        .when(focus_visible, |this| {
            this.child(focus::ring(colors.ring.opacity(0.5), px(RADIUS)))
        })
        .when(checked, |this| {
            this.child(
                div()
                    .size(rems(0.5))
                    .rounded_full()
                    .bg(colors.primary_foreground),
            )
        })
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.options.len();
        let selected = self.selected;
        let handles = focus::roving(
            (0..count).map(|index| (self.id.clone(), index.to_string()).into()),
            selected.filter(|index| *index < count).unwrap_or(0),
            window,
            cx,
        );
        let on_change = self.on_change;
        let select: ChangeHandler = Rc::new(move |index, window, cx| {
            if let Some(on_change) = &on_change
                && selected != Some(*index)
            {
                on_change(index, window, cx);
            }
        });

        let options: Vec<_> = self
            .options
            .into_iter()
            .zip(&handles)
            .enumerate()
            .map(|(index, (label, handle))| {
                let checked = selected == Some(index);
                let focus_visible = !self.disabled && focus::is_visible(handle, window);
                let select = select.clone();
                let mut option = OnOff::new(index.into(), label);
                option.checked = checked;
                option.disabled = self.disabled;
                option.on_change = Some(Box::new(move |_, window, cx| select(&index, window, cx)));
                option
                    .row(
                        Role::RadioButton,
                        handle,
                        indicator(checked, focus_visible, cx),
                        cx,
                    )
                    .debug_selector(move || format!("ruxtui-radio-{index}"))
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
            })
            .collect();

        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .items_start()
            .gap(space::SM)
            .when(!self.disabled, |this| {
                this.on_key_down(move |event, window, cx| {
                    if let Some(index) = focus::rove(&handles, event, window, cx) {
                        select(&index, window, cx);
                    }
                })
            })
            .children(options)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::{
        Button,
        components::testing::{click, draw, press, size_of},
    };

    /// Every index the group reported, the last being the selected one.
    type Changes = Rc<RefCell<Vec<usize>>>;

    fn open(cx: &mut TestAppContext, disabled: bool) -> (Changes, &mut VisualTestContext) {
        let changes = Changes::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let selected = log.borrow().last().copied();
            div()
                .child(
                    RadioGroup::new("plan", "Plan")
                        .options(["Free", "Team", "Company"])
                        .selected(selected)
                        .disabled(disabled)
                        .on_change(move |index, window, _| {
                            log.borrow_mut().push(*index);
                            window.refresh();
                        }),
                )
                .child(Button::new("next", "Next"))
        });
        (changes, cx)
    }

    #[gpui::test]
    fn a_click_on_the_label_selects_once(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, false);
        click(cx, "ruxtui-radio-1");
        click(cx, "ruxtui-radio-1");
        assert_eq!(*changes.borrow(), [1]);
        assert_eq!(size_of(cx, "ruxtui-radio-1").1, 20.);
    }

    #[gpui::test]
    fn arrows_select_and_wrap_around(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, false);
        press(cx, "tab space down right down up home end left");
        assert_eq!(*changes.borrow(), [0, 1, 2, 0, 2, 0, 2, 1]);
    }

    #[gpui::test]
    fn tab_stops_once_at_the_selected_option(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, false);
        click(cx, "ruxtui-radio-1");
        press(cx, "tab down shift-tab down");
        assert_eq!(*changes.borrow(), [1, 2]);
    }

    #[gpui::test]
    fn ignores_other_keys(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, false);
        press(cx, "tab ctrl-down a");
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, true);
        click(cx, "ruxtui-radio-1");
        press(cx, "tab down");
        assert!(changes.borrow().is_empty());
    }
}
