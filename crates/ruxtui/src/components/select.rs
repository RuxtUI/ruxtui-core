use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent, ParentElement, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, Styled, Window, div, prelude::*, px, rems,
};

use super::{
    Icon, IconName, focus,
    overlay::{self, Align, Placement, Side},
    picker_field::PickerField,
};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{ControlSize, space},
};

/// Absolute children start inside the border of the field.
const BORDER: Pixels = px(1.);
const MIN_LIST_WIDTH: f32 = 144.;
const MAX_LIST_HEIGHT: f32 = 288.;
const MIN_LIST_HEIGHT: f32 = 64.;

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

struct State {
    open: bool,
    /// Option the keyboard or the mouse is on.
    active: usize,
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

fn placement() -> Placement {
    Placement::new(Side::Bottom, Align::Start)
}

/// Tallest list that fits above or below the field, so that it never covers it.
fn max_list_height(field: Bounds<Pixels>, window_height: Pixels) -> Pixels {
    placement()
        .room(field, window_height)
        .clamp(px(MIN_LIST_HEIGHT), px(MAX_LIST_HEIGHT))
}

fn list(
    behavior: &Behavior,
    label: SharedString,
    focus: &FocusHandle,
    field: Bounds<Pixels>,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let state = behavior.state.read(cx);
    let close = behavior.clone();
    let surface = overlay::surface(cx)
        .id("list")
        .role(Role::ListBox)
        .aria_label(label)
        .debug_selector(|| "ruxtui-select-list".into())
        // GPUI only announces an active option inside the element with the focus, so the list
        // takes the focus of the field. The keys still reach the field, which is around it.
        .track_focus(&focus.clone().tab_stop(false))
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .w(field.size.width.max(px(MIN_LIST_WIDTH)))
        .max_h(max_list_height(field, window.viewport_size().height))
        .overflow_y_scroll()
        .track_scroll(&state.scroll)
        .p(space::XS)
        .children(
            (0..behavior.options.len())
                .map(|index| option(index, index == state.active, behavior, cx)),
        );
    // The field toggles the list itself.
    overlay::popup(field, placement(), move |_, cx| close.close(cx), surface)
}

impl Select {
    fn state(&self, focus: &FocusHandle, window: &mut Window, cx: &mut App) -> Entity<State> {
        let state = window.use_keyed_state((self.id.clone(), "list"), cx, |_, _| State {
            open: false,
            active: 0,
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
        // The open list turns the stop off, and every copy of a handle shares it.
        let focus = focus::handle(&self.id, window, cx).tab_stop(true);
        let state = self.state(&focus, window, cx);
        let open = state.read(cx).open;
        let behavior = Behavior {
            state: state.clone(),
            options: self.options.clone(),
            selected: self.selected,
            on_change: self.on_change,
        };

        let place = open
            .then(|| focus::handle(&(self.id.clone(), "place").into(), window, cx).tab_stop(false));

        let field = PickerField {
            id: &self.id,
            label: self.label.clone(),
            placeholder: self.placeholder,
            value: self
                .selected
                .and_then(|index| self.options.get(index).cloned()),
            icon: None,
            size: self.size,
            open: Some(open),
            waiting: false,
            content: None,
            place: place.clone(),
            disabled: self.disabled,
            invalid: false,
        }
        .draw(&focus, window, cx)
        .when(!self.disabled, |this| {
            let keys = behavior.clone();
            let click = behavior.clone();
            this.on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
                .on_click(move |event, _, cx| {
                    // Key presses are handled on key down, which also chooses.
                    if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        click.toggle(cx);
                    }
                })
        })
        .child(Icon::new(IconName::ChevronDown).color(cx.theme().colors.muted_foreground))
        .when_some(place, |this, place| {
            // Tab continues from the field. Whoever moves the focus runs after this.
            let next = place.clone();
            let this = this
                .on_action(move |_: &FocusNext, window, cx| {
                    window.focus(&next, cx);
                    cx.propagate();
                })
                .on_action(move |_: &FocusPrevious, window, cx| {
                    window.focus(&place, cx);
                    cx.propagate();
                });
            let bounds = overlay::trigger_bounds(&self.id, window, cx);
            this.child(
                div()
                    .absolute()
                    .inset(-BORDER)
                    .child(list(&behavior, self.label, &focus, bounds, window, cx)),
            )
        });

        let (wrapper, _) = overlay::trigger(&self.id, [field.into_any_element()], window, cx);
        wrapper.w_full()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, point, size};

    use super::*;
    use crate::components::testing::{draw, press};

    #[gpui::test]
    fn screen_readers_follow_the_active_option(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .w(px(200.))
                .child(Select::new("role", "Role").options(["Viewer", "Editor"]))
        });
        press(cx, "tab down");
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        assert!(tree.contains("\"ListBoxOption\""), "{tree}");
        assert!(
            !tree.contains("\"active_descendant_focus\": null"),
            "{tree}"
        );
    }

    #[test]
    fn list_height_follows_the_larger_side() {
        let field = |top: f32| Bounds::new(point(px(0.), px(top)), size(px(200.), px(32.)));
        assert_eq!(max_list_height(field(100.), px(800.)), px(MAX_LIST_HEIGHT));
        assert_eq!(max_list_height(field(114.), px(260.)), px(102.));
        assert_eq!(max_list_height(field(228.), px(260.)), px(216.));
        assert_eq!(max_list_height(field(4.), px(40.)), px(MIN_LIST_HEIGHT));
    }
}
