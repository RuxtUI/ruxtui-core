use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Decorations, Div, ElementId, IntoElement, MouseButton,
    MouseMoveEvent, ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowButton, WindowButtonLayout,
    WindowControlArea, WindowDecorations, WindowOptions, div, point, prelude::*, px, rems,
};

use super::{Icon, IconName};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// In pixels and not in rem, because the buttons that the system draws or places in the
/// bar do not follow the text size.
const HEIGHT: Pixels = px(40.);

/// The buttons of macOS are 16px tall, so this centers them in the bar.
const TRAFFIC_LIGHT_MARGIN: Pixels = px(12.);
const TRAFFIC_LIGHTS_WIDTH: Pixels = px(80.);

/// Width of a window button in Windows 11.
const CAPTION_BUTTON_WIDTH: Pixels = px(46.);

/// Leaves the main text of a control at 4.5:1 or more in both themes.
const INACTIVE_OPACITY: f32 = 0.6;

/// Who draws the window buttons and moves the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum System {
    MacOs,
    Windows,
    Linux,
    Browser,
}

impl System {
    const CURRENT: Self = if cfg!(target_family = "wasm") {
        Self::Browser
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else if cfg!(target_os = "windows") {
        Self::Windows
    } else {
        Self::Linux
    };

    /// Whether the application has to start the move. Windows does it by itself in a
    /// [`WindowControlArea::Drag`].
    fn moves_on_request(self) -> bool {
        matches!(self, Self::MacOs | Self::Linux)
    }

    fn button_layout(self, window: &Window, cx: &App) -> WindowButtonLayout {
        let none = [None; gpui::MAX_BUTTONS_PER_SIDE];
        let right = [
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
            Some(WindowButton::Close),
        ];
        let drawn_here = match self {
            Self::MacOs | Self::Browser => false,
            Self::Windows => true,
            Self::Linux => matches!(window.window_decorations(), Decorations::Client { .. }),
        };
        if !drawn_here || window.is_fullscreen() {
            return WindowButtonLayout {
                left: none,
                right: none,
            };
        }
        cx.button_layout()
            .unwrap_or(WindowButtonLayout { left: none, right })
    }
}

type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Bar that takes the place of the title bar of the system, with room for an icon, a
/// title and controls.
///
/// Open the window with [`TitleBar::window_options`] and put the bar at the top of it.
/// The bar moves the window, and a double click does what it does in the system. On
/// Windows and Linux it also draws the minimize, maximize and close buttons, and a right
/// click opens the window menu. On macOS it leaves room for the buttons of the system.
/// Wrap the root of the window with a [`WindowFrame`](super::WindowFrame), which draws the
/// border and the resize edges that Linux then leaves out.
///
/// What is added with `.child(...)`, [`center`](Self::center) and
/// [`trailing`](Self::trailing) does not move the window. Everything else in the bar does.
///
/// ```
/// # use gpui::prelude::*;
/// # use ruxtui::{Button, ButtonVariant, Icon, IconName, TitleBar, tokens::ControlSize};
/// TitleBar::new("title-bar")
///     .icon(Icon::new(IconName::Command))
///     .title("Acme")
///     .trailing(
///         Button::icon_only("settings", "Settings", IconName::Settings)
///             .variant(ButtonVariant::Ghost)
///             .size(ControlSize::Sm),
///     );
/// ```
#[derive(IntoElement)]
pub struct TitleBar {
    id: ElementId,
    icon: Option<AnyElement>,
    title: Option<SharedString>,
    children: Vec<AnyElement>,
    center: Option<AnyElement>,
    trailing: Vec<AnyElement>,
    on_close: Option<CloseHandler>,
    system: System,
}

impl TitleBar {
    /// Creates an empty bar. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            icon: None,
            title: None,
            children: Vec::new(),
            center: None,
            trailing: Vec::new(),
            on_close: None,
            system: System::CURRENT,
        }
    }

    /// Options for a window that draws its own title bar. `title` is the name that the
    /// system shows, for example in the taskbar.
    ///
    /// ```
    /// # use gpui::{WindowOptions, px, size};
    /// # use ruxtui::TitleBar;
    /// WindowOptions {
    ///     window_min_size: Some(size(px(480.), px(320.))),
    ///     ..TitleBar::window_options("Acme")
    /// };
    /// ```
    pub fn window_options(title: impl Into<SharedString>) -> WindowOptions {
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(TRAFFIC_LIGHT_MARGIN, TRAFFIC_LIGHT_MARGIN)),
            }),
            // Without it macOS also moves the window when a control in the bar is dragged.
            app_owns_titlebar_drag: true,
            window_decorations: Some(WindowDecorations::Client),
            // The corners and the shadow of the window are see-through on Linux.
            window_background: if System::CURRENT == System::Linux {
                WindowBackgroundAppearance::Transparent
            } else {
                WindowBackgroundAppearance::Opaque
            },
            ..WindowOptions::default()
        }
    }

    /// Shows an icon or a logo at the start of the bar.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Shows a title after the icon. It is cut when there is no room for it.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Shows a control, such as a search field, in the center of the bar.
    pub fn center(mut self, element: impl IntoElement) -> Self {
        self.center = Some(element.into_any_element());
        self
    }

    /// Adds a control to the end of the bar, before the window buttons.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }

    /// Called on Linux when the close button is pressed, instead of closing the window.
    /// On the other systems the button asks `Window::on_window_should_close`.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    fn window_button(&self, button: WindowButton, window: &Window, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let (label, icon, icon_size, area) = match button {
            WindowButton::Minimize => ("Minimize", IconName::Minus, 1., WindowControlArea::Min),
            WindowButton::Maximize if window.is_maximized() => {
                ("Restore", IconName::Copy, 0.875, WindowControlArea::Max)
            }
            WindowButton::Maximize => ("Maximize", IconName::Square, 0.875, WindowControlArea::Max),
            WindowButton::Close => ("Close", IconName::X, 1., WindowControlArea::Close),
        };
        let (hover, foreground) = if button == WindowButton::Close {
            (colors.destructive, colors.background)
        } else {
            let alpha = if theme.is_dark() { 0.5 } else { 1. };
            (colors.muted.opacity(alpha), colors.foreground)
        };
        let control = div()
            .id(button.id())
            .role(Role::Button)
            .aria_label(label)
            .debug_selector(move || format!("ruxtui-title-bar-{}", button.id()))
            .occlude()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .hover(|style| style.bg(hover).text_color(foreground))
            .active(|style| style.bg(hover.opacity(0.8)).text_color(foreground))
            .child(Icon::new(icon).size(rems(icon_size)));
        if self.system == System::Windows {
            // Windows acts on the press by itself, and shows Snap Layouts on hover.
            return control
                .w(CAPTION_BUTTON_WIDTH)
                .h_full()
                .window_control_area(area);
        }
        let on_close = self.on_close.clone();
        control
            .size(ControlSize::Sm.height())
            .rounded(theme.radius_sm())
            .on_click(move |_, window, cx| match button {
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
                WindowButton::Close => match &on_close {
                    Some(on_close) => on_close(window, cx),
                    None => window.remove_window(),
                },
            })
    }

    fn window_buttons(
        &self,
        buttons: impl IntoIterator<Item = Option<WindowButton>>,
        window: &Window,
        cx: &App,
    ) -> Option<Div> {
        let supported = window.window_controls();
        let buttons: Vec<_> = buttons
            .into_iter()
            .flatten()
            .filter(|button| match button {
                WindowButton::Minimize => supported.minimize && window.is_minimizable(),
                WindowButton::Maximize => supported.maximize && window.is_resizable(),
                WindowButton::Close => true,
            })
            .map(|button| self.window_button(button, window, cx))
            .collect();
        (!buttons.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .h_full()
                .when(self.system == System::Linux, |this| {
                    this.gap(space::XS).px(space::SM)
                })
                .children(buttons)
        })
    }

    /// Lets the bar move the window and answer to double and right clicks.
    fn move_window(&self, bar: Stateful<Div>, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let system = self.system;
        if system == System::Windows {
            // Windows treats this area as its own title bar, with every click on it.
            return bar.window_control_area(WindowControlArea::Drag);
        }
        if !system.moves_on_request() {
            return bar;
        }
        // The move starts with the first motion: starting it on the press would take the
        // double click away.
        let pressed = window.use_keyed_state((self.id.clone(), "pressed"), cx, |_, _| false);
        let set_pressed = |value: bool| {
            let pressed = pressed.clone();
            move |_: &mut Window, cx: &mut App| pressed.update(cx, |pressed, _| *pressed = value)
        };
        let (press, release) = (set_pressed(true), set_pressed(false));
        bar.on_mouse_down(MouseButton::Left, move |_, window, cx| press(window, cx))
            .on_mouse_up(MouseButton::Left, move |_, window, cx| release(window, cx))
            .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                let was_pressed =
                    pressed.update(cx, |pressed, _| std::mem::replace(pressed, false));
                if was_pressed && event.pressed_button == Some(MouseButton::Left) {
                    window.start_window_move();
                }
            })
            .on_click(move |event: &ClickEvent, window, _| {
                if event.click_count() != 2 {
                    return;
                }
                if system == System::MacOs {
                    window.titlebar_double_click();
                } else if window.is_resizable() {
                    window.zoom_window();
                }
            })
            .when(
                matches!(window.window_decorations(), Decorations::Client { .. })
                    && window.window_controls().window_menu,
                |this| {
                    this.on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position);
                    })
                },
            )
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Keeps the bar from seeing the mouse over a control, so that it does not move the
/// window.
fn control(element: AnyElement, active: bool) -> Div {
    div()
        .occlude()
        // Controls have their own colors, which the color of the bar does not reach.
        .when(!active, |this| this.opacity(INACTIVE_OPACITY))
        .child(element)
}

impl RenderOnce for TitleBar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let system = self.system;
        // Redraws the bar when the user changes the window buttons of the desktop.
        window.use_keyed_state((self.id.clone(), "layout"), cx, |window, cx| {
            cx.observe_button_layout_changed(window, |_, _, cx| cx.notify())
        });
        let layout = system.button_layout(window, cx);
        let left_buttons = self.window_buttons(layout.left, window, cx);
        let right_buttons = self.window_buttons(layout.right, window, cx);

        let colors = cx.theme().colors.clone();
        // A page does not know whether the window of the browser is active.
        let active = system == System::Browser || window.is_window_active();
        let bar = div()
            .id(self.id.clone())
            .role(Role::TitleBar)
            .when_some(self.title.clone(), |this, title| this.aria_label(title))
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .h(HEIGHT)
            .border_b_1()
            .border_color(colors.border)
            .text_color(if active {
                colors.foreground
            } else {
                colors.muted_foreground
            })
            .text_token(text::BASE);

        let section = || {
            div()
                .flex()
                .items_center()
                .h_full()
                .min_w_0()
                .gap(space::SM)
        };
        let start = section()
            .map(|this| {
                if system == System::MacOs {
                    this.pl(TRAFFIC_LIGHTS_WIDTH)
                } else if left_buttons.is_none() {
                    this.pl(space::MD)
                } else {
                    this
                }
            })
            .children(left_buttons)
            .children(self.icon.take().map(|icon| div().flex_none().child(icon)))
            .children(self.title.take().map(|title| {
                div()
                    .debug_selector(|| "ruxtui-title-bar-title".into())
                    .min_w_0()
                    .truncate()
                    .font_weight(weight::MEDIUM)
                    .child(title)
            }))
            .children(
                self.children
                    .drain(..)
                    .map(|child| control(child, active).flex_none()),
            );
        let center = self
            .center
            .take()
            .map(|center| control(center, active).min_w_0());
        let grows = center.is_some();
        let end = section()
            .children(
                self.trailing
                    .drain(..)
                    .map(|child| control(child, active).flex_none()),
            )
            .when(right_buttons.is_none(), |this| this.pr(space::MD))
            .children(right_buttons);

        // Both sides grow the same, which keeps the center in the middle. Their padding is
        // inside, because it would count as extra width here.
        let side = || div().flex().h_full().min_w_0();
        self.move_window(bar, window, cx)
            .child(side().flex_1().child(start))
            .children(center)
            .child(
                side()
                    .justify_end()
                    .map(|this| {
                        if grows {
                            this.flex_1()
                        } else {
                            this.flex_none()
                        }
                    })
                    .child(end),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{
        Modifiers, MouseDownEvent, MouseUpEvent, Point, TestAppContext, Tiling, VisualTestContext,
        size,
    };

    use super::*;
    use crate::components::testing::{click, draw};

    const MINIMIZE: &str = "ruxtui-title-bar-minimize";
    const MAXIMIZE: &str = "ruxtui-title-bar-maximize";
    const CLOSE: &str = "ruxtui-title-bar-close";
    const TITLE: &str = "ruxtui-title-bar-title";
    const SYSTEMS: [System; 4] = [
        System::MacOs,
        System::Windows,
        System::Linux,
        System::Browser,
    ];
    const CLIENT: Decorations = Decorations::Client {
        tiling: Tiling {
            top: false,
            left: false,
            right: false,
            bottom: false,
        },
    };

    fn block(selector: &'static str) -> Div {
        div()
            .debug_selector(move || selector.into())
            .w(px(60.))
            .h(px(20.))
    }

    /// An 800px wide window whose decorations are up to the application.
    fn open(
        cx: &mut TestAppContext,
        system: System,
        change: impl Fn(TitleBar) -> TitleBar + 'static,
    ) -> &mut VisualTestContext {
        let cx = draw(cx, move || {
            let bar = TitleBar {
                system,
                ..TitleBar::new("bar")
            };
            div()
                .w(px(800.))
                .debug_selector(|| "bar".into())
                .child(change(bar.title("Acme")))
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        decorate(cx, CLIENT);
        cx
    }

    fn decorate(cx: &mut VisualTestContext, decorations: Decorations) {
        let window = cx.update(|window, _| window.window_handle());
        cx.simulate_window_decorations_change(window, decorations);
        redraw(cx);
    }

    fn redraw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn drag(cx: &mut VisualTestContext, from: Point<Pixels>) {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        let to = from + point(px(6.), px(0.));
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    }

    fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<Pixels> {
        cx.debug_bounds(selector).expect("painted").center()
    }

    fn double_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
    }

    #[gpui::test]
    fn draws_the_window_buttons_that_the_system_does_not(cx: &mut TestAppContext) {
        for system in SYSTEMS {
            let cx = open(cx, system, |bar| bar);
            let drawn = matches!(system, System::Windows | System::Linux);
            for button in [MINIMIZE, MAXIMIZE, CLOSE] {
                let painted = cx.debug_bounds(button).is_some();
                assert_eq!(painted, drawn, "{system:?} {button}");
            }
            let height = cx.debug_bounds("bar").unwrap().size.height;
            assert_eq!(height, HEIGHT, "{system:?}");
        }
    }

    #[gpui::test]
    fn window_buttons_have_the_size_of_windows(cx: &mut TestAppContext) {
        let cx = open(cx, System::Windows, |bar| bar);
        let close = cx.debug_bounds(CLOSE).unwrap();
        assert_eq!(close.right(), px(800.));
        assert_eq!(close.top(), px(0.));
        // The rest is the bottom border of the bar.
        assert_eq!(close.size, size(px(46.), HEIGHT - px(1.)));
        assert_eq!(cx.debug_bounds(MAXIMIZE).unwrap().right(), close.left());
    }

    #[gpui::test]
    fn full_screen_hides_the_window_buttons(cx: &mut TestAppContext) {
        for system in [System::Windows, System::Linux] {
            let cx = open(cx, system, |bar| bar);
            cx.update(|window, _| window.toggle_fullscreen());
            redraw(cx);
            assert_eq!(cx.debug_bounds(CLOSE), None, "{system:?}");
        }
    }

    #[gpui::test]
    fn leaves_room_for_the_buttons_of_macos(cx: &mut TestAppContext) {
        let cx = open(cx, System::MacOs, |bar| bar);
        assert_eq!(cx.debug_bounds(TITLE).unwrap().left(), TRAFFIC_LIGHTS_WIDTH);
        cx.update(|window, _| window.toggle_fullscreen());
        redraw(cx);
        assert_eq!(cx.debug_bounds(TITLE).unwrap().left(), TRAFFIC_LIGHTS_WIDTH);
    }

    #[gpui::test]
    fn linux_draws_no_buttons_under_the_bar_of_the_desktop(cx: &mut TestAppContext) {
        let cx = open(cx, System::Linux, |bar| bar);
        decorate(cx, Decorations::Server);
        assert_eq!(cx.debug_bounds(CLOSE), None);
        assert!(cx.debug_bounds(TITLE).is_some());
    }

    #[gpui::test]
    fn a_side_without_buttons_takes_no_room(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            gpui::canvas(|_, _, _| {}, |_, _, _, _| {}).size(px(1.))
        });
        cx.update(|window, cx| {
            let bar = TitleBar::new("bar");
            let group = |buttons: &[WindowButton]| {
                bar.window_buttons(buttons.iter().copied().map(Some), window, cx)
            };
            assert!(group(&[WindowButton::Close]).is_some());
            assert!(group(&[]).is_none());
        });
    }

    #[gpui::test]
    fn closes_the_window(cx: &mut TestAppContext) {
        let visual = open(cx, System::Linux, |bar| bar);
        click(visual, CLOSE);
        assert!(cx.windows().is_empty());
    }

    #[gpui::test]
    fn the_caller_can_answer_to_close(cx: &mut TestAppContext) {
        let asked = Rc::new(Cell::new(false));
        let answer = asked.clone();
        let visual = open(cx, System::Linux, move |bar| {
            let answer = answer.clone();
            bar.on_close(move |_, _| answer.set(true))
        });
        click(visual, CLOSE);
        assert!(asked.get());
        assert_eq!(cx.windows().len(), 1);
    }

    // The window of the tests panics when it is asked to move, zoom or minimize, which
    // tells whether the bar asked for it.

    #[gpui::test]
    #[should_panic(expected = "not implemented")]
    fn dragging_the_title_moves_the_window(cx: &mut TestAppContext) {
        let cx = open(cx, System::Linux, |bar| bar);
        let title = center(cx, TITLE);
        drag(cx, title);
    }

    #[gpui::test]
    #[should_panic(expected = "not implemented")]
    fn dragging_an_empty_part_moves_the_window(cx: &mut TestAppContext) {
        let cx = open(cx, System::MacOs, |bar| bar);
        drag(cx, point(px(400.), px(20.)));
    }

    #[gpui::test]
    #[should_panic(expected = "not implemented")]
    fn double_click_maximizes(cx: &mut TestAppContext) {
        let cx = open(cx, System::Linux, |bar| bar);
        double_click(cx, point(px(400.), px(20.)));
    }

    #[gpui::test]
    #[should_panic(expected = "not implemented")]
    fn the_maximize_button_maximizes(cx: &mut TestAppContext) {
        let cx = open(cx, System::Linux, |bar| bar);
        click(cx, MAXIMIZE);
    }

    #[gpui::test]
    #[should_panic(expected = "not implemented")]
    fn the_minimize_button_minimizes(cx: &mut TestAppContext) {
        let cx = open(cx, System::Linux, |bar| bar);
        click(cx, MINIMIZE);
    }

    #[gpui::test]
    #[should_panic(expected = "not implemented")]
    fn right_click_opens_the_window_menu(cx: &mut TestAppContext) {
        let cx = open(cx, System::Linux, |bar| bar);
        let at = point(px(400.), px(20.));
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    }

    #[gpui::test]
    fn controls_do_not_move_the_window(cx: &mut TestAppContext) {
        for system in [System::Linux, System::MacOs] {
            let cx = open(cx, system, |bar| {
                bar.child(block("child"))
                    .center(block("center"))
                    .trailing(block("trailing"))
            });
            for selector in ["child", "center", "trailing"] {
                let at = center(cx, selector);
                drag(cx, at);
                double_click(cx, at);
                cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
            }
        }
    }

    #[gpui::test]
    fn a_press_that_does_not_drag_leaves_the_window_in_place(cx: &mut TestAppContext) {
        let cx = open(cx, System::MacOs, |bar| bar);
        let at = point(px(400.), px(20.));
        cx.simulate_click(at, Modifiers::default());
        cx.simulate_mouse_move(at, None, Modifiers::default());
        // Released outside the bar.
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(
            point(px(400.), px(300.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(at, None, Modifiers::default());
        // What it does on macOS is a choice of the user, and nothing in the tests.
        double_click(cx, at);
    }

    #[gpui::test]
    fn the_center_stays_in_the_middle(cx: &mut TestAppContext) {
        for system in SYSTEMS {
            let cx = open(cx, system, |bar| {
                bar.icon(Icon::new(IconName::Command))
                    .child(block("child"))
                    .center(block("center"))
            });
            assert_eq!(center(cx, "center").x, px(400.), "{system:?}");
            let title = cx.debug_bounds(TITLE).unwrap().right();
            assert!(cx.debug_bounds("child").unwrap().left() > title);
        }
    }

    #[gpui::test]
    fn a_long_title_keeps_the_window_buttons_in_place(cx: &mut TestAppContext) {
        let cx = open(cx, System::Windows, |bar| {
            bar.title("A very long title ".repeat(20))
        });
        assert_eq!(cx.debug_bounds(CLOSE).unwrap().right(), px(800.));
        let title = cx.debug_bounds(TITLE).unwrap().right();
        assert!(title <= cx.debug_bounds(MINIMIZE).unwrap().left());
    }

    #[gpui::test]
    fn draws_in_an_inactive_window(cx: &mut TestAppContext) {
        let cx = open(cx, System::Windows, |bar| bar);
        cx.deactivate_window();
        assert!(!cx.update(|window, _| window.is_window_active()));
        assert!(cx.debug_bounds(TITLE).is_some());
    }

    #[gpui::test]
    fn names_the_bar_and_the_buttons(cx: &mut TestAppContext) {
        let cx = open(cx, System::Windows, |bar| bar);
        cx.simulate_accessibility_activation();
        redraw(cx);
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("active");
        for label in ["Acme", "Minimize", "Maximize", "Close"] {
            assert!(tree.contains(&format!("\"label\": \"{label}\"")), "{label}");
        }
    }

    #[test]
    fn window_options_hide_the_bar_of_the_system() {
        let options = TitleBar::window_options("Acme");
        let titlebar = options.titlebar.expect("has a title");
        assert_eq!(titlebar.title, Some("Acme".into()));
        assert!(titlebar.appears_transparent);
        assert!(options.app_owns_titlebar_drag);
        assert_eq!(options.window_decorations, Some(WindowDecorations::Client));
    }
}
