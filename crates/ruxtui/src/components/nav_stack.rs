use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, ElementId, FocusHandle, IntoElement, KeyDownEvent, MouseButton,
    NavigationDirection, ParentElement, Pixels, RenderOnce, Role, SharedString, StyleRefinement,
    Styled, Window, div, prelude::*, px,
};

use super::{Button, ButtonVariant, IconName, focus, presence};
use crate::tokens::{ControlSize, TextToken as _, space, text, weight};

const DURATION: Duration = Duration::from_millis(200);
/// How far a page slides when it enters.
const SLIDE: Pixels = px(32.);

type BackHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pages that open one over the other, with a button that goes back.
///
/// It is controlled: the caller keeps the path to the open page and draws that page as
/// the child. Opening a page adds its name to the path, and [`on_back`](Self::on_back)
/// has to remove the last one. The first page has no button.
///
/// The button has the name of the page before. Alt+Left goes back too (Command+[ on
/// macOS), and so does the back button of a mouse.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::NavStack;
/// NavStack::new("account", ["Account", "Security"])
///     .on_back(|_window, _cx| println!("open Account"))
///     .child("Content of Security");
/// ```
#[derive(IntoElement)]
pub struct NavStack {
    id: ElementId,
    path: Vec<SharedString>,
    on_back: Option<BackHandler>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl NavStack {
    /// Creates a stack from the names of the pages, from the first to the open one. The
    /// `id` must be unique in the window.
    pub fn new<T: Into<SharedString>>(
        id: impl Into<ElementId>,
        path: impl IntoIterator<Item = T>,
    ) -> Self {
        Self {
            id: id.into(),
            path: path.into_iter().map(Into::into).collect(),
            on_back: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Called when the user goes back one page.
    pub fn on_back(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_back = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for NavStack {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for NavStack {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Moves the focus into the new page, when it was in the one that left.
fn follow_page(
    id: &ElementId,
    depth: usize,
    content: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    let drawn = window.use_keyed_state((id.clone(), "depth"), cx, |_, _| depth);
    if *drawn.read(cx) == depth {
        return;
    }
    drawn.update(cx, |drawn, _| *drawn = depth);
    if content.contains_focused(window, cx) {
        let content = content.clone();
        // The new page can only take focus once it is in the tree.
        window.defer(cx, move |window, cx| {
            window.focus(&content, cx);
            focus::step_within(&content, Window::focus_next, window, cx);
        });
    }
}

fn goes_back(event: &KeyDownEvent, cx: &App) -> bool {
    let keystroke = &event.keystroke;
    let modifiers = keystroke.modifiers;
    if modifiers.number_of_modifiers() != 1 {
        return false;
    }
    if cx.platform_info().is_mac() {
        modifiers.platform && keystroke.key == "["
    } else {
        modifiers.alt && keystroke.key == "left"
    }
}

impl RenderOnce for NavStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let depth = self.path.len();
        let content =
            focus::handle(&(self.id.clone(), "content").into(), window, cx).tab_stop(false);
        follow_page(&self.id, depth, &content, window, cx);
        let shown = presence::glide(DURATION, &self.id, depth as f32, false, window, cx);
        // From 1, when the page comes from the right, or -1, from the left, to 0.
        let away = (depth as f32 - shown).clamp(-1., 1.);

        let on_back = self.on_back.filter(|_| depth > 1);
        let previous = depth.checked_sub(2).map(|index| self.path[index].clone());
        let button = on_back.clone().zip(previous).map(|(on_back, name)| {
            Button::new("back", name)
                .icon(IconName::ChevronLeft)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .on_click(move |_, window, cx| on_back(window, cx))
        });
        let title = self.path.last().cloned().unwrap_or_default();
        let side = || div().flex().flex_1().min_w_0();

        let mut root = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(title.clone())
            .track_focus(&content)
            .flex()
            .flex_col()
            .gap(space::MD)
            .w_full()
            .min_h_0()
            .text_token(text::BASE);
        root.style().refine(&self.style);
        root.when_some(on_back, |this, on_back| {
            let on_key = on_back.clone();
            this.on_key_down(move |event, window, cx| {
                if goes_back(event, cx) {
                    cx.stop_propagation();
                    on_key(window, cx);
                }
            })
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                move |_, window, cx| {
                    cx.stop_propagation();
                    on_back(window, cx);
                },
            )
        })
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(space::SM)
                .h(ControlSize::Sm.height())
                .child(
                    side().child(
                        div()
                            .debug_selector(|| "ruxtui-nav-stack-back".into())
                            .min_w_0()
                            .children(button),
                    ),
                )
                .child(
                    div()
                        .id("title")
                        .debug_selector(|| "ruxtui-nav-stack-title".into())
                        .role(Role::Heading)
                        .aria_level(2)
                        .min_w_0()
                        .truncate()
                        .font_weight(weight::SEMIBOLD)
                        .child(title),
                )
                .child(side()),
        )
        .child(
            // Its own id, so that no page takes the state of the controls of another.
            div()
                .id(("page", depth))
                .debug_selector(|| "ruxtui-nav-stack-page".into())
                .relative()
                .left(SLIDE * away)
                .opacity(1. - away.abs())
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .children(self.children),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{MouseDownEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, press, wait};

    type Path = Rc<RefCell<Vec<&'static str>>>;

    /// Each page has a button that opens the next one.
    fn open(cx: &mut TestAppContext) -> (Path, &mut VisualTestContext) {
        let path: Path = Rc::new(RefCell::new(vec!["Account"]));
        let state = path.clone();
        let cx = draw(cx, move || {
            let (next, back) = (state.clone(), state.clone());
            let names = state.borrow().clone();
            NavStack::new("account", names)
                .w(px(400.))
                .on_back(move |window, _| {
                    back.borrow_mut().pop();
                    window.refresh();
                })
                .child(div().debug_selector(|| "open".into()).child(
                    Button::new("open", "Security").on_click(move |_, window, _| {
                        next.borrow_mut().push("Security");
                        window.refresh();
                    }),
                ))
        });
        (path, cx)
    }

    fn page_left(cx: &mut VisualTestContext) -> f32 {
        cx.debug_bounds("ruxtui-nav-stack-page")
            .unwrap()
            .left()
            .into()
    }

    #[gpui::test]
    fn the_first_page_has_no_way_back(cx: &mut TestAppContext) {
        let (path, cx) = open(cx);
        let width = |cx: &mut VisualTestContext| {
            cx.debug_bounds("ruxtui-nav-stack-back").unwrap().size.width
        };
        assert_eq!(width(cx), px(0.));
        press(cx, "tab alt-left");
        assert_eq!(*path.borrow(), ["Account"]);
        click(cx, "open");
        assert!(width(cx) > px(20.));
    }

    #[gpui::test]
    fn goes_back_by_button_keyboard_and_mouse(cx: &mut TestAppContext) {
        let (path, cx) = open(cx);
        click(cx, "open");
        assert_eq!(*path.borrow(), ["Account", "Security"]);
        click(cx, "ruxtui-nav-stack-back");
        assert_eq!(*path.borrow(), ["Account"]);

        click(cx, "open");
        press(cx, "alt-shift-left left");
        assert_eq!(path.borrow().len(), 2);
        press(
            cx,
            if cfg!(target_os = "macos") {
                "cmd-["
            } else {
                "alt-left"
            },
        );
        assert_eq!(path.borrow().len(), 1);

        click(cx, "open");
        let position = cx.debug_bounds("ruxtui-nav-stack-title").unwrap().center();
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Navigate(NavigationDirection::Back),
            click_count: 1,
            ..Default::default()
        });
        assert_eq!(path.borrow().len(), 1);
    }

    #[gpui::test]
    fn the_focus_goes_with_the_page(cx: &mut TestAppContext) {
        let (path, cx) = open(cx);
        press(cx, "tab enter");
        assert_eq!(path.borrow().len(), 2);
        press(cx, "enter");
        assert_eq!(path.borrow().len(), 1, "on the button that goes back");
        press(cx, "enter");
        assert_eq!(path.borrow().len(), 2, "on the first control of the page");
    }

    #[gpui::test]
    fn leaves_the_focus_alone_when_it_is_elsewhere(cx: &mut TestAppContext) {
        let (path, cx) = open(cx);
        path.borrow_mut().push("Security");
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.update(|window, cx| window.focused(cx)).is_none());
    }

    #[gpui::test]
    fn pages_slide_from_the_side_they_are_on(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        assert_eq!(page_left(cx), 0.);
        click(cx, "open");
        wait(cx, 20);
        assert!(page_left(cx) > 0.);
        wait(cx, 300);
        assert_eq!(page_left(cx), 0.);
        click(cx, "ruxtui-nav-stack-back");
        wait(cx, 20);
        assert!(page_left(cx) < 0.);
    }

    #[gpui::test]
    fn does_not_slide_with_reduced_motion(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (_, cx) = open(cx);
        click(cx, "open");
        assert_eq!(page_left(cx), 0.);
    }

    #[gpui::test]
    fn draws_without_a_path(cx: &mut TestAppContext) {
        let cx = draw(cx, || NavStack::new("empty", [""; 0]).w(px(200.)));
        assert!(cx.debug_bounds("ruxtui-nav-stack-title").is_some());
    }
}
