use std::rc::Rc;

use gpui::{
    Anchor, AnimationExt as _, App, Bounds, BoxShadow, CursorStyle, ElementId, Entity, FocusHandle,
    IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    Styled, Window, anchored, black, deferred, div, point, prelude::*, px, rems,
};

use super::{Icon, IconName, focus, overlay};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text},
};

const MIN_LIST_WIDTH: f32 = 144.;
const MAX_LIST_HEIGHT: f32 = 288.;
const MIN_LIST_HEIGHT: f32 = 64.;
const LIST_GAP: f32 = 4.;
const WINDOW_MARGIN: f32 = 8.;

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

struct State {
    open: bool,
    /// Option the keyboard or the mouse is on.
    active: usize,
    trigger: Bounds<Pixels>,
    scroll: ScrollHandle,
}

impl State {
    fn move_to(&mut self, index: usize) {
        self.active = index;
        self.scroll.scroll_to_item(index);
    }
}

/// Field that picks one option from a list.
///
/// It is controlled: the caller keeps the index of the selected option and updates
/// it in [`on_change`](Self::on_change). It fills the width of its container.
///
/// Up, Down, Enter and Space open the list. While it is open, the arrows, Home, End
/// and the first letter of an option move through it, Enter or Space choose, and
/// Escape or Tab close it.
///
/// ```
/// # use ruxtui::Select;
/// Select::new("role", "Role")
///     .options(["Viewer", "Editor", "Owner"])
///     .selected(Some(1))
///     .on_change(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    options: Rc<[SharedString]>,
    selected: Option<usize>,
    size: ControlSize,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Select {
    /// Creates an empty select. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: SharedString::default(),
            options: Rc::new([]),
            selected: None,
            size: ControlSize::default(),
            disabled: false,
            on_change: None,
        }
    }

    /// Text shown while nothing is selected.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the options, in the order they appear.
    pub fn options<T: Into<SharedString>>(mut self, options: impl IntoIterator<Item = T>) -> Self {
        self.options = options.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the index of the selected option.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the index of the option the user chose.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// What the event handlers need, shared by the field and its list.
#[derive(Clone)]
struct Behavior {
    state: Entity<State>,
    options: Rc<[SharedString]>,
    selected: Option<usize>,
    on_change: Option<ChangeHandler>,
}

impl Behavior {
    fn toggle(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open = !state.open && !self.options.is_empty();
            state.move_to(self.selected.unwrap_or(0));
            cx.notify();
        });
    }

    fn close(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open = false;
            cx.notify();
        });
    }

    fn move_to(&self, index: usize, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.move_to(index);
            cx.notify();
        });
    }

    fn choose(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.close(cx);
        if let Some(on_change) = &self.on_change
            && self.selected != Some(index)
        {
            on_change(&index, window, cx);
        }
    }

    fn starting_with(&self, letter: &str, active: usize) -> Option<usize> {
        let letter = letter.to_lowercase();
        let count = self.options.len();
        (1..=count)
            .map(|step| (active + step) % count)
            .find(|index| self.options[*index].to_lowercase().starts_with(&letter))
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let state = self.state.read(cx);
        let (open, active) = (state.open, state.active);
        let last = self.options.len().saturating_sub(1);
        match (open, keystroke.key.as_str()) {
            (false, "up" | "down" | "enter" | "space") => self.toggle(cx),
            (true, "up") => self.move_to(active.saturating_sub(1), cx),
            (true, "down") => self.move_to((active + 1).min(last), cx),
            (true, "home") => self.move_to(0, cx),
            (true, "end") => self.move_to(last, cx),
            (true, "enter" | "space") => self.choose(active, window, cx),
            (true, "escape") => self.close(cx),
            (true, letter) => match self.starting_with(letter, active) {
                Some(index) => self.move_to(index, cx),
                None => return,
            },
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn option(index: usize, is_active: bool, behavior: &Behavior, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let is_selected = behavior.selected == Some(index);
    let label = behavior.options[index].clone();
    let hover = behavior.clone();
    let choose = behavior.clone();
    div()
        .id(index)
        .role(Role::ListBoxOption)
        .aria_label(label.clone())
        .aria_selected(is_selected)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(behavior.options.len())
        .when(is_active, |this| this.aria_active_descendant())
        .debug_selector(|| format!("ruxtui-option-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(space::SM)
        .py(space::XS)
        .px(px(6.))
        .rounded(theme.radius_sm())
        .cursor_pointer()
        .when(is_active, |this| this.bg(theme.colors.muted))
        .on_mouse_move(move |_, _, cx| {
            // Not `move_to`: scrolling under the pointer would select another option.
            hover.state.update(cx, |state, cx| {
                if state.active != index {
                    state.active = index;
                    cx.notify();
                }
            });
        })
        .on_click(move |_, window, cx| choose.choose(index, window, cx))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(
            div()
                .flex_none()
                .size(rems(1.))
                .when(is_selected, |this| this.child(Icon::new(IconName::Check))),
        )
}

/// Tallest list that fits above or below the field, so that it never covers it.
fn max_list_height(field: Bounds<Pixels>, window_height: Pixels) -> Pixels {
    let room = field.top().max(window_height - field.bottom());
    (room - px(LIST_GAP + WINDOW_MARGIN)).clamp(px(MIN_LIST_HEIGHT), px(MAX_LIST_HEIGHT))
}

fn list(behavior: &Behavior, label: SharedString, window: &Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let state = behavior.state.read(cx);
    let trigger = state.trigger;
    let close = behavior.clone();
    let shadow = |y: f32, blur: f32, spread: f32| BoxShadow {
        color: black().opacity(0.1),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };

    let popup = div()
        .id("list")
        .role(Role::ListBox)
        .aria_label(label)
        .debug_selector(|| "ruxtui-select-list".into())
        .occlude()
        // Keeps focus on the field, which handles the keyboard.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .on_mouse_down_out(move |event, _, cx| {
            // The field toggles the list itself.
            if !trigger.contains(&event.position) {
                close.close(cx);
            }
        })
        .flex()
        .flex_col()
        .w(trigger.size.width.max(px(MIN_LIST_WIDTH)))
        .max_h(max_list_height(trigger, window.viewport_size().height))
        .overflow_y_scroll()
        .track_scroll(&state.scroll)
        .p(space::XS)
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.colors.foreground.opacity(0.1))
        .bg(theme.colors.popover)
        .shadow(vec![shadow(4., 6., -1.), shadow(2., 4., -2.)])
        .text_color(theme.colors.popover_foreground)
        .text_token(text::BASE)
        .children(
            (0..behavior.options.len())
                .map(|index| option(index, index == state.active, behavior, cx)),
        );

    // Placed relative to the field so it follows it in the same frame.
    let field = Bounds::new(point(px(0.), px(0.)), trigger.size);
    div().absolute().top_0().left_0().child(
        deferred(
            anchored()
                .position_mode(gpui::AnchoredPositionMode::Local)
                .anchor(Anchor::TopLeft)
                .attach(field, Anchor::BottomLeft)
                .offset(point(px(0.), px(LIST_GAP)))
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(
                    popup.with_animation("fade", overlay::fade_in(), |this, progress| {
                        this.opacity(progress)
                    }),
                ),
        )
        .with_priority(overlay::POPUP_LAYER),
    )
}

impl Select {
    fn state(&self, focus: &FocusHandle, window: &mut Window, cx: &mut App) -> Entity<State> {
        let state = window.use_keyed_state((self.id.clone(), "list"), cx, |_, _| State {
            open: false,
            active: 0,
            trigger: Bounds::default(),
            scroll: ScrollHandle::new(),
        });
        // Tab, or a click on another control, closes the list.
        let keeps_open = focus.is_focused(window) && !self.disabled;
        let last = self.options.len().saturating_sub(1);
        state.update(cx, |state, _| {
            state.open &= keeps_open;
            state.active = state.active.min(last);
        });
        state
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = !self.disabled && focus::is_visible(&focus, window);
        let state = self.state(&focus, window, cx);
        let open = state.read(cx).open;
        let behavior = Behavior {
            state: state.clone(),
            options: self.options.clone(),
            selected: self.selected,
            on_change: self.on_change,
        };

        let theme = cx.theme();
        let colors = &theme.colors;
        let hover = colors.input.opacity(if theme.is_dark() { 0.5 } else { 0. });
        let radius = match self.size {
            ControlSize::Sm => theme.radius_sm(),
            ControlSize::Md | ControlSize::Lg => theme.radius,
        };
        let value = self
            .selected
            .and_then(|index| self.options.get(index).cloned());
        let value_color = if value.is_some() {
            colors.foreground
        } else {
            colors.muted_foreground
        };

        let field = div()
            .id(self.id)
            .role(Role::ComboBox)
            .aria_label(self.label.clone())
            .aria_expanded(open)
            .when_some(value.clone(), |this, value| this.aria_value(value))
            .aria_placeholder(self.placeholder.clone())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .w_full()
            .h(self.size.height())
            .pl(ControlSize::PADDING)
            .pr(space::SM)
            .rounded(radius)
            .border_1()
            .border_color(if focus_visible {
                colors.ring
            } else {
                colors.input
            })
            .bg(theme.control_fill())
            .text_color(value_color)
            .text_token(self.size.text())
            .when(focus_visible, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), radius))
            })
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let keys = behavior.clone();
                let click = behavior.clone();
                focus::track(this, &focus, cx)
                    .cursor_pointer()
                    .hover(|style| style.bg(hover))
                    .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
                    .on_click(move |event, _, cx| {
                        // Key presses are handled on key down, which also chooses.
                        if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            click.toggle(cx);
                        }
                    })
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(value.unwrap_or(self.placeholder)),
            )
            .child(Icon::new(IconName::ChevronDown).color(colors.muted_foreground));

        div()
            .relative()
            .w_full()
            .on_children_prepainted(move |children, _, cx| {
                state.update(cx, |state, _| state.trigger = children[0]);
            })
            .child(field)
            .when(open, |this| {
                this.child(list(&behavior, self.label, window, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn list_height_follows_the_larger_side() {
        let field = |top: f32| Bounds::new(point(px(0.), px(top)), size(px(200.), px(32.)));
        assert_eq!(max_list_height(field(100.), px(800.)), px(MAX_LIST_HEIGHT));
        assert_eq!(max_list_height(field(114.), px(260.)), px(102.));
        assert_eq!(max_list_height(field(228.), px(260.)), px(216.));
        assert_eq!(max_list_height(field(4.), px(40.)), px(MIN_LIST_HEIGHT));
    }
}
