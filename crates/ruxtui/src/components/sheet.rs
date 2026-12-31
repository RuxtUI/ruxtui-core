use std::time::Duration;

use gpui::{
    AnyElement, App, ElementId, Empty, IntoElement, ParentElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px, relative, rems,
};

use super::{
    ScrollArea, Side,
    drawer::Pull,
    modal::{self, Modal},
    window_frame,
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

const MAX_WIDTH: f32 = 384.;
const DRAWER_WIDTH: f32 = 640.;
/// Part of the window that it covers at most, so that there is a backdrop to click.
const COVER: f32 = 0.75;
/// Distance that it slides while it fades.
const SLIDE: f32 = 40.;
const DURATION: Duration = Duration::from_millis(200);
/// Room for the focus rings, which would be cut at the edge of what scrolls.
const RING_ROOM: f32 = 4.;

/// Panel that slides in from an edge of the window, over the page.
///
/// It works like [`Dialog`](super::Dialog): render it always, set [`open`](Self::open),
/// and close it in [`on_close`](Self::on_close), which runs on Escape, on the close
/// button and on a click outside. While open, Tab stays inside. Closing gives focus back
/// to the control that had it.
///
/// On the left and on the right it is as tall as the window. At the top and at the
/// bottom it is as wide as the window and as tall as its content. Content that does not
/// fit scrolls between the title and the footer.
///
/// It slides out when it closes, so keep passing the same content.
///
/// [`Styled`] methods adjust the panel, for example `.max_w(px(560.))`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, Sheet, Side};
/// Sheet::new("filters", "Filters")
///     .description("They apply to every list.")
///     .side(Side::Left)
///     .open(true)
///     .on_close(|_window, _cx| { /* ... */ })
///     .child("Content")
///     .action(Button::new("apply", "Apply"));
/// ```
#[derive(IntoElement)]
pub struct Sheet {
    modal: Modal,
    side: Side,
    /// Whether it is a [`Drawer`](super::Drawer), which the user drags down.
    pub(super) drags: bool,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Sheet {
    /// Creates a closed sheet on the right. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        let mut modal = Modal::new(id.into(), title.into());
        modal.duration = DURATION;
        Self {
            modal,
            side: Side::Right,
            drags: false,
            children: Vec::new(),
            actions: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Supporting text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.modal.description = Some(description.into());
        self
    }

    /// Edge of the window that it comes from.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.modal.open = open;
        self
    }

    /// Adds a control to the footer, which is a column. Call it once for each, the main
    /// action first.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Called when the user asks to close the sheet.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.modal.on_close(handler);
        self
    }
}

impl ParentElement for Sheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Sheet {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Sheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let title = self.modal.title.clone();
        let description = self.modal.description.clone();
        let (id, open) = (self.modal.id.clone(), self.modal.open);
        let Some(shown) = self.modal.follow(window, cx) else {
            return Empty.into_any_element();
        };
        let entering = shown.progress() == 0.;
        let pull = self
            .drags
            .then(|| Pull::follow(&id, open, entering, window, cx));
        let pulled = pull.as_ref().map_or(px(0.), |pull| pull.distance);
        let grip = pull.map(|pull| pull.grip(shown.on_close(), cx));
        let colors = &cx.theme().colors;

        let header = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(rems(0.125))
            .p(space::LG)
            .child(
                div()
                    .text_token(text::LG)
                    .pr(space::XL)
                    .font_weight(weight::MEDIUM)
                    .child(title.clone()),
            )
            .children(
                description.map(|text| div().text_color(colors.muted_foreground).child(text)),
            );

        let header = match grip {
            Some(grip) => grip.child(header),
            None => header,
        };

        let body = (!self.children.is_empty()).then(|| {
            ScrollArea::new("body", title)
                .mx(px(RING_ROOM))
                .my(px(-RING_ROOM))
                .rounded(cx.theme().radius)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::LG)
                        .px(space::MD)
                        .py(px(RING_ROOM))
                        .children(self.children),
                )
        });

        let footer = (!self.actions.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(space::SM)
                .mt_auto()
                .p(space::LG)
                .children(self.actions)
        });

        let slide = px(SLIDE * (1. - shown.progress()));
        let mut panel = shown
            .panel("ruxtui-sheet", cx)
            .gap(space::LG)
            .border_color(colors.border)
            .shadow_lg()
            .map(|this| match self.side {
                Side::Top => this.top(-slide).border_b_1(),
                Side::Right => this.left(slide).border_l_1(),
                Side::Bottom => this.top(slide + pulled).border_t_1(),
                Side::Left => this.left(-slide).border_r_1(),
            })
            .map(|this| match self.side {
                Side::Top | Side::Bottom => this
                    .w_full()
                    .max_h(window_frame::content_bounds(window).size.height * COVER),
                Side::Left | Side::Right => this.h_full().w(relative(COVER)).max_w(px(MAX_WIDTH)),
            });
        if self.drags {
            panel = panel
                .max_w(px(DRAWER_WIDTH))
                .border_x_1()
                .rounded_t(cx.theme().radius_xl());
        }
        panel.style().refine(&self.style);

        let backdrop = modal::backdrop(window, cx)
            .map(|this| match self.side {
                Side::Top | Side::Left => this.justify_start(),
                Side::Bottom | Side::Right => this.justify_end(),
            })
            .when(matches!(self.side, Side::Top | Side::Bottom), |this| {
                this.flex_col().items_center()
            })
            .child(
                panel
                    .child(header)
                    .children(body)
                    .children(footer)
                    .child(shown.close_button("ruxtui-sheet-close", space::MD)),
            );
        shown.layer(backdrop, window)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::{
        Button, Theme,
        components::testing::{click, draw, press, size_of, wait},
    };

    #[derive(Clone)]
    struct Page {
        open: Rc<Cell<bool>>,
        side: Side,
        /// Height of the content between the two buttons of the body.
        content: f32,
        clicks: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Page {
        fn button(&self, name: &'static str) -> Button {
            let clicks = self.clicks.clone();
            Button::new(name, name).on_click(move |_, _, _| clicks.borrow_mut().push(name))
        }

        fn sheet(&self) -> Sheet {
            let open = self.open.clone();
            Sheet::new("sheet", "Settings")
                .description("For this project.")
                .side(self.side)
                .open(self.open.get())
                .on_close(move |window, _| {
                    open.set(false);
                    window.refresh();
                })
                .child(self.button("first"))
                .child(
                    div()
                        .debug_selector(|| "content".into())
                        .flex_none()
                        .h(px(self.content)),
                )
                .child(self.button("last"))
                .action(
                    div()
                        .debug_selector(|| "action".into())
                        .flex()
                        .flex_col()
                        .child(self.button("save")),
                )
        }

        fn show(&self, cx: &mut VisualTestContext) {
            self.open.set(true);
            cx.update(|window, _| window.refresh());
            wait(cx, 200);
        }

        fn take(&self) -> Vec<&'static str> {
            self.clicks.take()
        }
    }

    fn page(cx: &mut TestAppContext, side: Side, content: f32) -> (Page, &mut VisualTestContext) {
        let page = Page {
            open: Rc::default(),
            side,
            content,
            clicks: Rc::default(),
        };
        let state = page.clone();
        let cx = draw(cx, move || {
            let open = state.open.clone();
            div()
                .size(px(300.))
                .child(Button::new("open", "Open").on_click(move |_, window, _| {
                    open.set(true);
                    window.refresh();
                }))
                .child(state.sheet())
        });
        cx.simulate_resize(size(px(1000.), px(600.)));
        (page, cx)
    }

    fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(selector).expect(selector)
    }

    fn is_shown(cx: &mut VisualTestContext) -> bool {
        wait(cx, 300);
        cx.debug_bounds("ruxtui-sheet").is_some()
    }

    #[gpui::test]
    fn sits_on_each_side_of_the_window(cx: &mut TestAppContext) {
        // Border, header of 16 + 24 + 2 + 20 + 16, body of 32 + 16 + 50 + 16 + 32, footer of
        // 16 + 32 + 16 and the two gaps.
        let height = 1. + 78. + 16. + 146. + 16. + 64.;
        for (side, x, y, width, height) in [
            (Side::Right, 616., 0., 384., 600.),
            (Side::Left, 0., 0., 384., 600.),
            (Side::Top, 0., 0., 1000., height),
            (Side::Bottom, 0., 600. - height, 1000., height),
        ] {
            let (page, cx) = page(cx, side, 50.);
            page.show(cx);
            let expected = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
            assert_eq!(bounds(cx, "ruxtui-sheet"), expected, "{side:?}");
            let action = bounds(cx, "action");
            let border = if side == Side::Top { 1. } else { 0. };
            assert_eq!(
                action.bottom(),
                expected.bottom() - px(16. + border),
                "{side:?}: the footer is at the bottom"
            );
        }
    }

    #[gpui::test]
    fn leaves_part_of_a_small_window_free(cx: &mut TestAppContext) {
        for (side, expected) in [(Side::Right, (300., 400.)), (Side::Bottom, (400., 300.))] {
            let (page, cx) = page(cx, side, 900.);
            cx.simulate_resize(size(px(400.), px(400.)));
            page.show(cx);
            assert_eq!(size_of(cx, "ruxtui-sheet"), expected, "{side:?}");
        }
    }

    #[gpui::test]
    fn slides_in_from_its_side_and_out_again(cx: &mut TestAppContext) {
        for (side, x, y) in [
            (Side::Right, 1., 0.),
            (Side::Left, -1., 0.),
            (Side::Top, 0., -1.),
            (Side::Bottom, 0., 1.),
        ] {
            let (page, cx) = page(cx, side, 50.);
            page.show(cx);
            let rest = bounds(cx, "ruxtui-sheet").origin;
            press(cx, "escape");
            wait(cx, 20);
            let moved = bounds(cx, "ruxtui-sheet").origin - rest;
            let distance = f32::from(moved.x) * x + f32::from(moved.y) * y;
            assert!(distance > 1. && distance < SLIDE, "{side:?}: {distance}");
            assert_eq!(f32::from(moved.x) * y + f32::from(moved.y) * x, 0.);
            wait(cx, 100);
            assert!(cx.debug_bounds("ruxtui-sheet").is_some(), "still leaving");
            assert!(!is_shown(cx));

            page.open.set(true);
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            let entering = bounds(cx, "ruxtui-sheet").origin - rest;
            assert!(f32::from(entering.x) * x + f32::from(entering.y) * y > 1.);
            wait(cx, 200);
            assert_eq!(bounds(cx, "ruxtui-sheet").origin, rest);
        }
    }

    #[gpui::test]
    fn does_not_slide_with_reduced_motion(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (page, cx) = page(cx, Side::Left, 50.);
        page.open.set(true);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(bounds(cx, "ruxtui-sheet").left(), px(0.));
        press(cx, "escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-sheet").is_none());
    }

    #[gpui::test]
    fn keeps_focus_inside_and_gives_it_back(cx: &mut TestAppContext) {
        let (page, cx) = page(cx, Side::Right, 50.);
        press(cx, "tab enter");
        assert!(is_shown(cx));
        press(
            cx,
            "enter tab enter tab enter tab tab enter shift-tab shift-tab enter",
        );
        assert_eq!(page.take(), ["first", "last", "save", "first", "save"]);
        press(cx, "escape");
        assert!(!is_shown(cx));
        press(cx, "enter");
        assert!(is_shown(cx), "focus is back on the button");
    }

    #[gpui::test]
    fn closes_with_the_mouse(cx: &mut TestAppContext) {
        let (page, cx) = page(cx, Side::Right, 50.);
        page.show(cx);
        click(cx, "content");
        click(cx, "action");
        assert!(is_shown(cx), "a click inside keeps it");
        assert_eq!(page.take(), ["save"]);

        click(cx, "ruxtui-sheet-close");
        assert!(!is_shown(cx));

        page.show(cx);
        cx.simulate_click(point(px(20.), px(16.)), Modifiers::default());
        assert!(!is_shown(cx), "a click on the page only closes it");
    }

    #[gpui::test]
    fn long_content_scrolls_between_title_and_footer(cx: &mut TestAppContext) {
        for side in [Side::Right, Side::Top] {
            let (page, cx) = page(cx, side, 2000.);
            page.show(cx);
            let panel = bounds(cx, "ruxtui-sheet");
            let action = bounds(cx, "action");
            assert!(action.bottom() < panel.bottom());
            let start = bounds(cx, "content").top();

            press(cx, "tab enter");
            assert_eq!(page.take(), ["last"]);
            let content = bounds(cx, "content");
            assert!(content.top() < start - px(1000.), "Tab scrolls to it");
            assert!(content.bottom() < action.top());
            assert_eq!(bounds(cx, "action"), action, "the footer stays");

            press(cx, "home");
            assert_eq!(bounds(cx, "content").top(), start);
        }
    }

    #[gpui::test]
    fn tells_screen_readers_what_it_is(cx: &mut TestAppContext) {
        let (page, cx) = page(cx, Side::Right, 50.);
        cx.simulate_accessibility_activation();
        page.show(cx);
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap();
        for expected in [
            r#""role": "Dialog""#,
            r#""label": "Settings""#,
            r#""description": "For this project.""#,
            r#""label": "Close""#,
        ] {
            assert!(tree.contains(expected), "{expected}");
        }
    }

    #[gpui::test]
    fn works_with_only_a_title_in_both_themes(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            Sheet::new("sheet", "Settings")
                .open(true)
                .side(Side::Bottom)
                .h(px(200.))
        });
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            press(cx, "enter escape");
            assert!(is_shown(cx), "without a handler it stays");
            assert_eq!(size_of(cx, "ruxtui-sheet").1, 200.);
        }
    }
}
