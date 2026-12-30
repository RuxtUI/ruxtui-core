use std::rc::Rc;

use gpui::{
    AccessibleAction, AnyElement, App, Bounds, ClickEvent, Div, ElementId, Entity, Hsla,
    IntoElement, KeyDownEvent, ParentElement, Pixels, Point, RenderOnce, Role, SharedString,
    Stateful, Styled, Subscription, Window, black, checkerboard, div, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rems, rgba, white,
};

use super::{
    Align, Icon, IconName, Input, InputChange, Popover, drag, focus, picker_field::PickerField,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

const WIDTH: f32 = 248.;
const AREA_HEIGHT: f32 = 144.;
const BAR_HEIGHT: f32 = 12.;
const THUMB: f32 = 14.;
const SWATCH: f32 = 24.;
/// Steps of the arrows with Shift, and of Page Up and Page Down.
const PAGE: f32 = 10.;

type ChangeHandler = Rc<dyn Fn(&Hsla, &mut Window, &mut App)>;

/// Words that a [`ColorPicker`] announces. The default is English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorPickerNames {
    /// Name of the square that picks the shade.
    pub shade: SharedString,
    /// Name of the bar that picks the hue.
    pub hue: SharedString,
    /// Name of the bar that picks how opaque the color is.
    pub opacity: SharedString,
    /// Name of the field with the code of the color.
    pub code: SharedString,
    /// Name of the group of ready colors.
    pub swatches: SharedString,
}

impl Default for ColorPickerNames {
    fn default() -> Self {
        Self {
            shade: "Saturation and brightness".into(),
            hue: "Hue".into(),
            opacity: "Opacity".into(),
            code: "Hex code".into(),
            swatches: "Colors".into(),
        }
    }
}

/// Hue, saturation, brightness and opacity, from 0 to 1. The square of the picker is
/// saturation by brightness, which [`Hsla`] does not have.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsva {
    h: f32,
    s: f32,
    v: f32,
    a: f32,
}

impl Hsva {
    fn color(self) -> Hsla {
        let lightness = self.v * (1. - self.s / 2.);
        let room = lightness.min(1. - lightness);
        Hsla {
            h: self.h,
            s: if room > 0. {
                (self.v - lightness) / room
            } else {
                0.
            },
            l: lightness,
            a: self.a,
        }
    }

    /// Takes the place of `self`. A gray has no hue and black has no saturation, so those
    /// stay as they are and the thumbs do not jump.
    fn follow(self, color: Hsla) -> Self {
        let v = color.l + color.s * color.l.min(1. - color.l);
        let s = if v > 0. {
            2. * (1. - color.l / v)
        } else {
            self.s
        };
        Self {
            h: if v > 0. && s > 0. { color.h } else { self.h },
            s,
            v,
            a: color.a,
        }
    }
}

/// The color as the screen shows it, to compare without rounding errors. The conversion
/// of GPUI cuts the decimals, which turns `#F15322` into `#F15222`.
fn code(color: Hsla) -> u32 {
    let color = color.to_rgb();
    let byte = |channel: f32| (channel * 255.).round() as u8;
    u32::from_be_bytes([color.r, color.g, color.b, color.a].map(byte))
}

fn format(color: Hsla, opacity: bool) -> SharedString {
    let code = code(color);
    if opacity && code & 0xFF != 0xFF {
        format!("#{code:08X}").into()
    } else {
        format!("#{:06X}", code >> 8).into()
    }
}

/// Reads 3, 6 or 8 digits, with or without the `#`.
fn parse(text: &str, opacity: bool) -> Option<Hsla> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    let code = match digits.len() {
        3 => {
            let digit = |place: u32| ((number >> place) & 0xF) * 0x11;
            (digit(8) << 24) | (digit(4) << 16) | (digit(0) << 8) | 0xFF
        }
        6 => (number << 8) | 0xFF,
        8 if opacity => number,
        _ => return None,
    };
    Some(rgba(code).into())
}

struct State {
    open: bool,
    hsva: Hsva,
    /// Last color drawn. When the caller passes another one, the picker follows it.
    shown: u32,
    opacity: bool,
    text: Entity<Input>,
    on_change: Option<ChangeHandler>,
    _text_changes: Subscription,
}

impl State {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| Input::new("", cx).size(ControlSize::Sm));
        let text_changes =
            cx.subscribe_in(&text, window, |state, _, event, window, cx| match event {
                InputChange::Change(text) => {
                    if let Some(color) = parse(text, state.opacity) {
                        state.pick(state.hsva.follow(color), window, cx);
                    }
                }
                InputChange::Submit => {
                    state.open = false;
                    cx.notify();
                }
            });
        Self {
            open: false,
            hsva: Hsva {
                h: 0.,
                s: 0.,
                v: 0.,
                a: 1.,
            },
            shown: 0,
            opacity: false,
            text,
            on_change: None,
            _text_changes: text_changes,
        }
    }

    /// Changes the color without touching what the user is typing.
    fn pick(&mut self, hsva: Hsva, window: &mut Window, cx: &mut Context<Self>) {
        self.hsva = hsva;
        let color = hsva.color();
        let changed = std::mem::replace(&mut self.shown, code(color)) != code(color);
        cx.notify();
        if changed && let Some(on_change) = self.on_change.clone() {
            on_change(&color, window, cx);
        }
    }

    fn write_code(&mut self, cx: &mut Context<Self>) {
        let text = format(self.hsva.color(), self.opacity);
        self.text.update(cx, |input, cx| input.set_value(text, cx));
    }

    fn follow(&mut self, value: Hsla, cx: &mut Context<Self>) {
        if self.shown != code(value) {
            self.shown = code(value);
            self.hsva = self.hsva.follow(value);
            self.write_code(cx);
        }
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if open {
            self.write_code(cx);
        }
        cx.notify();
    }
}

/// Field that picks a color: a square for the shade, a bar for the hue, the code of the
/// color and, if there are any, ready colors.
///
/// It is controlled: the caller keeps the color, passes it to [`value`](Self::value) and
/// updates it in [`on_change`](Self::on_change), which also runs while dragging. It fills
/// the width of its container.
///
/// In the square and in the bars the arrows move one step, and ten with Shift. The code
/// takes 3 or 6 digits, or 8 with [`opacity`](Self::opacity).
///
/// ```
/// # use gpui::rgb;
/// # use ruxtui::ColorPicker;
/// ColorPicker::new("accent", "Accent color")
///     .value(rgb(0xF15322))
///     .swatches([("Coral", rgb(0xF15322)), ("Ocean", rgb(0x0284C7))])
///     .on_change(|color, _window, _cx| println!("{color}"));
/// ```
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    label: SharedString,
    value: Hsla,
    opacity: bool,
    swatches: Vec<(SharedString, Hsla)>,
    names: ColorPickerNames,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
    on_change: Option<ChangeHandler>,
}

impl ColorPicker {
    /// Creates a picker with black. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: black(),
            opacity: false,
            swatches: Vec::new(),
            names: ColorPickerNames::default(),
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Sets the current color.
    pub fn value(mut self, color: impl Into<Hsla>) -> Self {
        self.value = color.into();
        self
    }

    /// Lets the user pick how opaque the color is. Otherwise every color is opaque.
    pub fn opacity(mut self, opacity: bool) -> Self {
        self.opacity = opacity;
        self
    }

    /// Adds ready colors, each with its name for screen readers.
    pub fn swatches<N: Into<SharedString>, C: Into<Hsla>>(
        mut self,
        swatches: impl IntoIterator<Item = (N, C)>,
    ) -> Self {
        let swatches = swatches.into_iter();
        self.swatches = swatches
            .map(|(name, color)| (name.into(), color.into()))
            .collect();
        self
    }

    /// Changes the words it announces, for other languages.
    pub fn names(mut self, names: ColorPickerNames) -> Self {
        self.names = names;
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

    /// Marks the color as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called with the new color while the user picks one.
    pub fn on_change(mut self, handler: impl Fn(&Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// One of the values that a thumb moves along.
#[derive(Clone, Copy)]
enum Channel {
    Hue,
    Saturation,
    Brightness,
    Opacity,
}

impl Channel {
    /// Steps from one end to the other.
    fn steps(self) -> f32 {
        match self {
            Self::Hue => 360.,
            _ => 100.,
        }
    }

    fn get(self, hsva: Hsva) -> f32 {
        match self {
            Self::Hue => hsva.h,
            Self::Saturation => hsva.s,
            Self::Brightness => hsva.v,
            Self::Opacity => hsva.a,
        }
    }

    fn set(self, hsva: &mut Hsva, value: f32) {
        let value = value.clamp(0., 1.);
        match self {
            Self::Hue => hsva.h = value,
            Self::Saturation => hsva.s = value,
            Self::Brightness => hsva.v = value,
            Self::Opacity => hsva.a = value,
        }
    }

    /// Value in steps, as the user reads it.
    fn number(self, hsva: Hsva) -> f32 {
        (self.get(hsva) * self.steps()).round()
    }
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior(Entity<State>);

impl Behavior {
    fn change(&self, edit: impl FnOnce(&mut Hsva), window: &mut Window, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            let mut hsva = state.hsva;
            edit(&mut hsva);
            state.pick(hsva, window, cx);
            state.write_code(cx);
        });
    }

    fn step(&self, channel: Channel, steps: f32, window: &mut Window, cx: &mut App) {
        self.change(
            |hsva| {
                let number = channel.number(*hsva) + steps;
                channel.set(hsva, number / channel.steps());
            },
            window,
            cx,
        );
    }

    /// Moves `across` with Left and Right, and `up` with Up and Down.
    fn on_key_down(
        &self,
        across: Channel,
        up: Channel,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let step = if modifiers.shift { PAGE } else { 1. };
        let (channel, steps) = match keystroke.key.as_str() {
            "left" => (across, -step),
            "right" => (across, step),
            "down" => (up, -step),
            "up" => (up, step),
            "pagedown" => (up, -PAGE),
            "pageup" => (up, PAGE),
            "home" => (across, -across.steps()),
            "end" => (across, across.steps()),
            _ => return,
        };
        self.step(channel, steps, window, cx);
        cx.stop_propagation();
    }
}

fn fraction(position: Pixels, start: Pixels, length: Pixels) -> f32 {
    ((position - start) / length.max(px(1.))).clamp(0., 1.)
}

/// Where the thumb of a bar can go: its center never reaches the ends.
fn bar_fraction(pointer: Point<Pixels>, bar: Bounds<Pixels>) -> f32 {
    let start = bar.left() + px(THUMB / 2.);
    fraction(pointer.x, start, bar.size.width - px(THUMB))
}

fn thumb(color: Hsla, focused: bool, cx: &App) -> Div {
    let ring = cx.theme().colors.ring;
    div()
        .absolute()
        .size(px(THUMB))
        .rounded_full()
        .border_2()
        .border_color(white())
        .bg(color)
        .shadow_sm()
        .child(
            // Shows the white border over a light color.
            div()
                .absolute()
                .inset(px(-3.))
                .rounded_full()
                .border_1()
                .border_color(black().opacity(0.4)),
        )
        .when(focused, |this| {
            this.child(focus::ring(ring, px(THUMB / 2.)).inset(px(-6.)))
        })
}

/// Pattern behind a color that is not opaque.
fn see_through(cx: &App) -> Div {
    div()
        .absolute()
        .size_full()
        .bg(checkerboard(cx.theme().colors.ring.opacity(0.4), 4.))
}

impl ColorPicker {
    /// A control inside the popup that moves with the pointer and the keyboard. The
    /// channels are the one of Left and Right and the one of Up and Down.
    fn track(
        &self,
        name: &'static str,
        (across, up): (Channel, Channel),
        behavior: &Behavior,
        on_move: impl Fn(&mut Hsva, Point<Pixels>, Bounds<Pixels>) + Clone + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, bool) {
        let id = (self.id.clone(), name);
        let focus = focus::handle(&id.clone().into(), window, cx);
        let dragging = window.use_keyed_state((ElementId::from(id), "drag"), cx, |_, _| false);
        let focused = focus::is_visible(&focus, window);
        let keys = behavior.clone();
        let step = |steps: f32| {
            let behavior = behavior.clone();
            move |_: Option<&_>, window: &mut Window, cx: &mut App| {
                behavior.step(across, steps, window, cx);
            }
        };
        let pointer = behavior.clone();
        let track = focus::track(div().id(name), &focus, cx)
            .role(Role::Slider)
            .debug_selector(move || format!("ruxtui-color-{name}"))
            .relative()
            .flex_none()
            .w_full()
            .cursor_pointer()
            .on_key_down(move |event, window, cx| {
                keys.on_key_down(across, up, event, window, cx);
            })
            .on_a11y_action(AccessibleAction::Increment, step(1.))
            .on_a11y_action(AccessibleAction::Decrement, step(-1.))
            .child(drag::area(
                dragging,
                focus,
                move |position, bounds, window, cx| {
                    pointer.change(|hsva| on_move(hsva, position, bounds), window, cx);
                },
            ));
        (track, focused)
    }

    fn shade(
        &self,
        hsva: Hsva,
        behavior: &Behavior,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (area, focused) = self.track(
            "shade",
            (Channel::Saturation, Channel::Brightness),
            behavior,
            |hsva, pointer, area| {
                hsva.s = fraction(pointer.x, area.left(), area.size.width);
                hsva.v = 1. - fraction(pointer.y, area.top(), area.size.height);
            },
            window,
            cx,
        );
        let radius = cx.theme().radius_sm();
        let layer = || div().absolute().size_full().rounded(radius);
        let fade = |angle: f32, color: Hsla| {
            layer().bg(linear_gradient(
                angle,
                linear_color_stop(color, 0.),
                linear_color_stop(color.opacity(0.), 1.),
            ))
        };
        let pure = Hsva {
            s: 1.,
            v: 1.,
            a: 1.,
            ..hsva
        };
        area.aria_label(self.names.shade.clone())
            .aria_value(format!(
                "{}%, {}%",
                Channel::Saturation.number(hsva),
                Channel::Brightness.number(hsva)
            ))
            .h(px(AREA_HEIGHT))
            .child(layer().bg(pure.color()))
            .child(fade(90., white()))
            .child(fade(0., black()))
            .child(
                thumb(Hsva { a: 1., ..hsva }.color(), focused, cx)
                    .left(relative(hsva.s))
                    .top(relative(1. - hsva.v))
                    .ml(px(-THUMB / 2.))
                    .mt(px(-THUMB / 2.)),
            )
            .into_any_element()
    }

    fn bar(
        &self,
        channel: Channel,
        hsva: Hsva,
        behavior: &Behavior,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (name, label) = match channel {
            Channel::Opacity => ("opacity", self.names.opacity.clone()),
            _ => ("hue", self.names.hue.clone()),
        };
        let (bar, focused) = self.track(
            name,
            (channel, channel),
            behavior,
            move |hsva, pointer, bar| channel.set(hsva, bar_fraction(pointer, bar)),
            window,
            cx,
        );
        let shade = Hsva { a: 1., ..hsva }.color();
        let pure = |h| Hsva {
            h,
            s: 1.,
            v: 1.,
            a: 1.,
        };
        let (color, background) = match channel {
            Channel::Opacity => {
                let gradient = div()
                    .absolute()
                    .size_full()
                    .rounded_full()
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(shade.opacity(0.), 0.),
                        linear_color_stop(shade, 1.),
                    ));
                let background = div()
                    .absolute()
                    .size_full()
                    .child(see_through(cx).rounded_full())
                    .child(gradient);
                (shade, background)
            }
            _ => {
                // GPUI blends two colors at a time.
                let parts = (0..6u8).map(|part| {
                    let edge = |place: u8| pure(f32::from(place) / 6.).color();
                    div()
                        .flex_1()
                        .h_full()
                        .when(part == 0, |this| this.rounded_l_full())
                        .when(part == 5, |this| this.rounded_r_full())
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(edge(part), 0.),
                            linear_color_stop(edge(part + 1), 1.),
                        ))
                });
                let background = div().absolute().size_full().flex().children(parts);
                (pure(hsva.h).color(), background)
            }
        };
        bar.aria_label(label)
            .aria_numeric_value(channel.number(hsva).into())
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(channel.steps().into())
            .aria_numeric_value_step(1.)
            .h(px(BAR_HEIGHT))
            .child(background)
            .child(
                // As wide as the path of the thumb, so that it stops at both ends.
                div()
                    .absolute()
                    .left_0()
                    .right(px(THUMB))
                    .top(px((BAR_HEIGHT - THUMB) / 2.))
                    .child(thumb(color, focused, cx).left(relative(channel.get(hsva)))),
            )
            .into_any_element()
    }

    fn swatch_list(
        &self,
        current: u32,
        behavior: &Behavior,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let count = self.swatches.len();
        if count == 0 {
            return None;
        }
        let selected = self
            .swatches
            .iter()
            .position(|(_, color)| code(*color) == current);
        let handles = focus::roving(
            (0..count).map(|index| (self.id.clone(), format!("swatch-{index}")).into()),
            selected.unwrap_or(0),
            window,
            cx,
        );
        let colors: Rc<[Hsla]> = self.swatches.iter().map(|(_, color)| *color).collect();
        let pick = {
            let behavior = behavior.clone();
            move |index: usize, window: &mut Window, cx: &mut App| {
                behavior.change(|hsva| *hsva = hsva.follow(colors[index]), window, cx);
            }
        };
        let radius = cx.theme().radius_sm();
        let (border, ring) = (cx.theme().colors.border, cx.theme().colors.ring);
        let options: Vec<_> = self
            .swatches
            .iter()
            .zip(&handles)
            .enumerate()
            .map(|(index, ((name, color), handle))| {
                let is_selected = selected == Some(index);
                let pick = pick.clone();
                focus::track(div().id(index), handle, cx)
                    .role(Role::RadioButton)
                    .aria_label(name.clone())
                    .aria_toggled(is_selected.into())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .debug_selector(move || format!("ruxtui-swatch-{index}"))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(SWATCH))
                    .rounded(radius)
                    .border_1()
                    .border_color(border)
                    .bg(*color)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| pick(index, window, cx))
                    .when(is_selected, |this| {
                        let mark = if color.l > 0.6 { black() } else { white() };
                        this.child(Icon::new(IconName::Check).color(mark))
                    })
                    .when(focus::is_visible(handle, window), |this| {
                        this.child(focus::ring(ring.opacity(0.5), radius))
                    })
            })
            .collect();
        let list = div()
            .id("swatches")
            .role(Role::RadioGroup)
            .aria_label(self.names.swatches.clone())
            .flex()
            .flex_wrap()
            .gap(rems(0.375))
            .on_key_down(move |event, window, cx| {
                if let Some(index) = focus::rove(&handles, event, window, cx) {
                    pick(index, window, cx);
                }
            })
            .children(options);
        Some(list.into_any_element())
    }

    fn field(&self, open: bool, state: Entity<State>, window: &mut Window, cx: &mut App) -> Div {
        let focus = focus::handle(&self.id, window, cx);
        let text = format(self.value, self.opacity);
        let sample = div()
            .relative()
            .flex_none()
            .size(rems(1.))
            .child(see_through(cx).rounded(px(4.)))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(cx.theme().colors.border)
                    .bg(self.value),
            );
        let arrow = Icon::new(IconName::ChevronDown).color(cx.theme().colors.muted_foreground);
        let field = PickerField {
            id: &self.id,
            label: self.label.clone(),
            placeholder: SharedString::default(),
            value: Some(text.clone()),
            icon: None,
            size: self.size,
            open: Some(open),
            waiting: false,
            content: Some(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .child(sample)
                    .child(text)
                    .into_any_element(),
            ),
            place: None,
            disabled: self.disabled,
            invalid: self.invalid,
        }
        .draw(&focus, window, cx)
        .debug_selector(|| "ruxtui-color-picker".into())
        .when(!self.disabled, |this| {
            let (press, click) = (state.clone(), state);
            this.on_key_down(move |event, _, cx| {
                let keystroke = &event.keystroke;
                if keystroke.modifiers.modified()
                    || !matches!(keystroke.key.as_str(), "enter" | "space" | "down")
                {
                    return;
                }
                // The Enter that closed the picker may still be down.
                if !event.is_held {
                    press.update(cx, |state, cx| state.set_open(true, cx));
                }
                cx.stop_propagation();
            })
            .on_click(move |event, _, cx| {
                // Key presses are handled on key down.
                if !matches!(event, ClickEvent::Keyboard(_)) {
                    click.update(cx, |state, cx| state.set_open(!open, cx));
                }
            })
        })
        .child(arrow);
        div().w_full().child(field)
    }
}

impl RenderOnce for ColorPicker {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self.opacity {
            self.value.a = 1.;
        }
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, State::new);
        let (open, hsva, text) = state.update(cx, |state, cx| {
            state.open &= !self.disabled;
            state.opacity = self.opacity;
            state.on_change = self.on_change.clone();
            state.follow(self.value, cx);
            (state.open, state.hsva, state.text.clone())
        });
        let field = self.field(open, state.clone(), window, cx);
        let popover = Popover::of_field(
            self.id.clone(),
            self.label.clone(),
            field.into_any_element(),
        )
        .open(open)
        .align(Align::Start);
        if !open {
            return popover;
        }

        text.update(cx, |text, _| text.label = self.names.code.clone());
        let behavior = Behavior(state.clone());
        let shade = self.shade(hsva, &behavior, window, cx);
        let hue = self.bar(Channel::Hue, hsva, &behavior, window, cx);
        let opacity = self
            .opacity
            .then(|| self.bar(Channel::Opacity, hsva, &behavior, window, cx));
        let swatches = self.swatch_list(code(self.value), &behavior, window, cx);
        popover
            .on_open_change(move |open, _, cx| {
                state.update(cx, |state, cx| state.set_open(*open, cx));
            })
            .w(px(WIDTH))
            .gap(space::MD)
            .child(shade)
            .child(hue)
            .children(opacity)
            .child(text)
            .children(swatches)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, rgb};

    use super::*;
    use crate::components::testing::{click, draw, press, size_of};

    const FIELD: &str = "ruxtui-color-picker";
    const SHADE: &str = "ruxtui-color-shade";
    const HUE: &str = "ruxtui-color-hue";
    const OPACITY: &str = "ruxtui-color-opacity";
    const RED: u32 = 0xFF0000FF;

    type Colors = Rc<RefCell<Vec<u32>>>;

    /// A picker that starts with red and keeps every color it reports.
    fn show(
        cx: &mut TestAppContext,
        configure: impl Fn(ColorPicker) -> ColorPicker + 'static,
    ) -> (Colors, &mut VisualTestContext) {
        let colors = Rc::new(RefCell::new(vec![RED]));
        let log = colors.clone();
        let cx = draw(cx, move || {
            let value = rgba(*log.borrow().last().unwrap());
            let log = log.clone();
            div().w(px(200.)).child(configure(
                ColorPicker::new("color", "Color")
                    .value(value)
                    .swatches([("Green", rgb(0x00FF00)), ("Blue", rgb(0x0000FF))])
                    .on_change(move |color, window, _| {
                        log.borrow_mut().push(code(*color));
                        window.refresh();
                    }),
            ))
        });
        (colors, cx)
    }

    fn last(colors: &Colors) -> u32 {
        *colors.borrow().last().unwrap()
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("ruxtui-popover").is_some()
    }

    #[test]
    fn colors_survive_the_way_through_hsva() {
        let start = Hsva {
            h: 0.,
            s: 0.,
            v: 0.,
            a: 1.,
        };
        for number in [
            RED, 0x00FF00FF, 0xF15322FF, 0x808080FF, 0xFFFFFFFF, 0x000000FF, 0x12345678,
        ] {
            let color = Hsla::from(rgba(number));
            assert_eq!(code(start.follow(color).color()), number, "{number:08X}");
        }
    }

    #[test]
    fn a_gray_keeps_the_hue_and_black_the_saturation() {
        let start = Hsva {
            h: 0.6,
            s: 0.4,
            v: 0.5,
            a: 1.,
        };
        assert_eq!(start.follow(rgb(0x808080).into()).h, 0.6);
        let black = start.follow(rgb(0).into());
        assert_eq!((black.h, black.s, black.v), (0.6, 0.4, 0.));
    }

    #[test]
    fn reads_and_writes_codes() {
        for (text, expected) in [
            ("#F15322", Some(0xF15322FF)),
            (" f15322 ", Some(0xF15322FF)),
            ("#abc", Some(0xAABBCCFF)),
            ("#F1532280", None),
            ("#F1", None),
            ("", None),
            ("#ggg", None),
            ("+12345", None),
        ] {
            assert_eq!(parse(text, false).map(code), expected, "{text}");
        }
        assert_eq!(parse("#F1532280", true).map(code), Some(0xF1532280));
        let half = rgba(0xF1532280).into();
        assert_eq!(format(half, true), "#F1532280");
        assert_eq!(format(half, false), "#F15322");
        assert_eq!(format(rgb(0xF15322).into(), true), "#F15322");
    }

    #[gpui::test]
    fn opens_and_closes(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, |picker| picker);
        assert_eq!(size_of(cx, FIELD), (200., 32.));
        click(cx, FIELD);
        assert!(is_open(cx));
        press(cx, "escape");
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(is_open(cx));
        cx.simulate_click(point(px(700.), px(500.)), Modifiers::default());
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn the_arrows_move_the_shade_and_the_hue(cx: &mut TestAppContext) {
        let (colors, cx) = show(cx, |picker| picker);
        press(cx, "tab enter");
        press(cx, "shift-down");
        assert_eq!(last(&colors), 0xE60000FF);
        press(cx, "pagedown shift-up shift-up up");
        assert_eq!(last(&colors), RED);
        press(cx, "home");
        assert_eq!(last(&colors), 0xFFFFFFFF);
        press(cx, "end left");
        assert_eq!(last(&colors), 0xFF0303FF);
        press(cx, "right tab");
        for _ in 0..12 {
            press(cx, "pageup");
        }
        assert_eq!(last(&colors), 0x00FF00FF);
        press(cx, "home left");
        assert_eq!(last(&colors), RED);
    }

    #[gpui::test]
    fn the_hue_moves_even_when_the_color_has_none(cx: &mut TestAppContext) {
        let (colors, cx) = show(cx, |picker| picker);
        press(cx, "tab enter home tab");
        for _ in 0..12 {
            press(cx, "pageup");
        }
        assert_eq!(last(&colors), 0xFFFFFFFF, "still white");
        press(cx, "shift-tab end");
        assert_eq!(last(&colors), 0x00FF00FF);
    }

    #[gpui::test]
    fn dragging_picks_and_goes_on_outside(cx: &mut TestAppContext) {
        let (colors, cx) = show(cx, |picker| picker.opacity(true));
        click(cx, FIELD);
        click(cx, SHADE);
        assert_eq!(last(&colors), 0x804040FF);
        let shade = cx.debug_bounds(SHADE).unwrap();
        let start = shade.center();
        let beyond = shade.bottom_right() + point(px(50.), px(50.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(beyond, MouseButton::Left, Modifiers::default());
        assert_eq!(last(&colors), 0x000000FF);
        cx.simulate_mouse_up(beyond, MouseButton::Left, Modifiers::default());
        let corner = shade.top_right();
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(corner, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(corner, MouseButton::Left, Modifiers::default());
        assert_eq!(last(&colors), RED);
        click(cx, HUE);
        assert_eq!(last(&colors), 0x00FFFFFF);
        click(cx, OPACITY);
        assert_eq!(last(&colors), 0x00FFFF80);
    }

    #[gpui::test]
    fn the_code_can_be_typed(cx: &mut TestAppContext) {
        let (colors, cx) = show(cx, |picker| picker);
        press(cx, "tab enter tab tab");
        let everything = if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        };
        cx.simulate_keystrokes(everything);
        cx.simulate_input("#0080FF");
        assert_eq!(last(&colors), 0x0080FFFF);
        press(cx, "backspace");
        assert_eq!(last(&colors), 0x0080FFFF, "a partial code changes nothing");
        press(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(last(&colors), 0x0080FFFF);
    }

    #[gpui::test]
    fn swatches_are_one_stop_and_the_arrows_pick(cx: &mut TestAppContext) {
        let (colors, cx) = show(cx, |picker| picker);
        press(cx, "tab enter");
        click(cx, "ruxtui-swatch-1");
        assert_eq!(last(&colors), 0x0000FFFF);
        press(cx, "left");
        assert_eq!(last(&colors), 0x00FF00FF);
        press(cx, "tab down");
        assert_eq!(last(&colors), 0x00FC00FF, "Tab goes around to the square");
        assert!(is_open(cx));
    }

    #[gpui::test]
    fn without_opacity_every_color_is_opaque(cx: &mut TestAppContext) {
        let (colors, cx) = show(cx, |picker| picker.value(rgba(0xFF000080)));
        press(cx, "tab enter");
        assert!(cx.debug_bounds(OPACITY).is_none());
        press(cx, "down");
        assert_eq!(last(&colors), 0xFC0000FF);
    }

    #[gpui::test]
    fn a_disabled_picker_does_not_open(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, |picker| picker.disabled(true).invalid(true));
        click(cx, FIELD);
        press(cx, "tab enter");
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn screen_readers_hear_names_and_values(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, |picker| {
            picker.opacity(true).names(ColorPickerNames {
                hue: "Matiz".into(),
                ..Default::default()
            })
        });
        press(cx, "tab enter");
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap();
        for expected in [
            "\"Color\"",
            "\"#FF0000\"",
            "\"100%, 100%\"",
            "\"Matiz\"",
            "\"Opacity\"",
            "\"Hex code\"",
            "\"RadioGroup\"",
            "\"Green\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
    }
}
