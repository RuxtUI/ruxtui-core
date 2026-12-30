use gpui::{
    AnyElement, App, Bounds, BoxShadow, Corners, CursorStyle, Decorations, Div, Edges, IntoElement,
    MouseButton, Pixels, RenderOnce, ResizeEdge, StyleRefinement, Styled, Tiling, Window, black,
    div, point, prelude::*, px,
};

use crate::ActiveTheme;

/// Width of the shadow, which is also where the window can be resized from.
const SHADOW: Pixels = px(12.);
/// How far a corner reaches along the edges.
const CORNER: Pixels = px(24.);

type Content = Box<dyn FnOnce(StyleRefinement) -> AnyElement>;

/// Frame of a window that draws its own [`TitleBar`](super::TitleBar) on Linux, where the
/// desktop then leaves out the corners, the border, the shadow and the edges that resize.
/// The corners are square and the edges are plain where the window touches the screen or
/// another window.
///
/// Wrap the root of the window with it on every system. Where the system draws the frame,
/// as macOS and Windows do, it only shows its content.
///
/// ```
/// # use gpui::{App, IntoElement, ParentElement};
/// # use ruxtui::{TitleBar, WindowFrame, app_root};
/// # fn root(cx: &App) -> impl IntoElement {
/// WindowFrame::new(app_root(cx).child(TitleBar::new("title-bar").title("Acme")))
/// # }
/// ```
#[derive(IntoElement)]
pub struct WindowFrame {
    content: Content,
}

impl WindowFrame {
    /// Frames the root element of the window, usually [`app_root`](crate::app_root). The
    /// frame gives it its size, corners, border and shadow.
    pub fn new<E: IntoElement + Styled + 'static>(mut root: E) -> Self {
        Self {
            content: Box::new(move |style| {
                root.style().refine(&style);
                root.into_any_element()
            }),
        }
    }

    /// Radius of each corner of the window. GPUI does not cut the content at round
    /// corners, so an element with a background that reaches one has to round it too.
    ///
    /// ```
    /// # use gpui::{App, Div, Styled, Window, div};
    /// # use ruxtui::{ActiveTheme, WindowFrame};
    /// # fn sidebar(window: &Window, cx: &App) -> Div {
    /// div()
    ///     .bg(cx.theme().colors.muted)
    ///     .rounded_bl(WindowFrame::corner_radii(window, cx).bottom_left)
    /// # }
    /// ```
    pub fn corner_radii(window: &Window, cx: &App) -> Corners<Pixels> {
        let Decorations::Client { tiling } = window.window_decorations() else {
            return Corners::default();
        };
        let radius = |tiled: bool| if tiled { px(0.) } else { cx.theme().radius };
        Corners {
            top_left: radius(tiling.top || tiling.left),
            top_right: radius(tiling.top || tiling.right),
            bottom_left: radius(tiling.bottom || tiling.left),
            bottom_right: radius(tiling.bottom || tiling.right),
        }
    }
}

/// The edges without a frame, or `None` when the window has none at all.
fn framed(window: &Window) -> Option<Tiling> {
    // Only the frame sets an inset, and it takes it back when the desktop draws the frame.
    let inset = window.client_inset().is_some_and(|inset| inset > px(0.));
    match window.window_decorations() {
        Decorations::Client { tiling } if inset => Some(tiling),
        _ => None,
    }
}

/// Width of the shadow on each side.
fn insets(tiling: Tiling) -> Edges<Pixels> {
    let inset = |tiled: bool| if tiled { px(0.) } else { SHADOW };
    Edges {
        top: inset(tiling.top),
        right: inset(tiling.right),
        bottom: inset(tiling.bottom),
        left: inset(tiling.left),
    }
}

/// The window without its shadow, for layers that cover it.
pub(super) fn content_bounds(window: &Window) -> Bounds<Pixels> {
    let edges = framed(window).map(insets).unwrap_or_default();
    let viewport = window.viewport_size();
    Bounds::from_corners(
        point(edges.left, edges.top),
        point(viewport.width - edges.right, viewport.height - edges.bottom),
    )
}

/// A layer with the size and the corners of [`content_bounds`].
pub(super) fn cover(window: &Window, cx: &App) -> Div {
    let size = content_bounds(window).size;
    let radii = match framed(window) {
        Some(_) => WindowFrame::corner_radii(window, cx),
        None => Corners::default(),
    };
    div()
        .w(size.width)
        .h(size.height)
        .rounded_tl(radii.top_left)
        .rounded_tr(radii.top_right)
        .rounded_bl(radii.bottom_left)
        .rounded_br(radii.bottom_right)
}

/// The edges and corners that resize the window. The corners come last, over the edges.
fn resize_edges(tiling: Tiling) -> Vec<(ResizeEdge, CursorStyle)> {
    use CursorStyle::{
        ResizeLeftRight, ResizeUpDown, ResizeUpLeftDownRight, ResizeUpRightDownLeft,
    };
    let Tiling {
        top,
        left,
        right,
        bottom,
    } = tiling;
    [
        (top, ResizeEdge::Top, ResizeUpDown),
        (bottom, ResizeEdge::Bottom, ResizeUpDown),
        (left, ResizeEdge::Left, ResizeLeftRight),
        (right, ResizeEdge::Right, ResizeLeftRight),
        (top || left, ResizeEdge::TopLeft, ResizeUpLeftDownRight),
        (top || right, ResizeEdge::TopRight, ResizeUpRightDownLeft),
        (
            bottom || left,
            ResizeEdge::BottomLeft,
            ResizeUpRightDownLeft,
        ),
        (
            bottom || right,
            ResizeEdge::BottomRight,
            ResizeUpLeftDownRight,
        ),
    ]
    .into_iter()
    .filter(|(tiled, ..)| !tiled)
    .map(|(_, edge, cursor)| (edge, cursor))
    .collect()
}

fn resize_handle(edge: ResizeEdge, cursor: CursorStyle) -> Div {
    let handle = div()
        .absolute()
        .debug_selector(move || format!("ruxtui-window-frame-{edge:?}"));
    match edge {
        ResizeEdge::Top => handle.top_0().left_0().right_0().h(SHADOW),
        ResizeEdge::Bottom => handle.bottom_0().left_0().right_0().h(SHADOW),
        ResizeEdge::Left => handle.left_0().top_0().bottom_0().w(SHADOW),
        ResizeEdge::Right => handle.right_0().top_0().bottom_0().w(SHADOW),
        ResizeEdge::TopLeft => handle.top_0().left_0().size(CORNER),
        ResizeEdge::TopRight => handle.top_0().right_0().size(CORNER),
        ResizeEdge::BottomLeft => handle.bottom_0().left_0().size(CORNER),
        ResizeEdge::BottomRight => handle.bottom_0().right_0().size(CORNER),
    }
    // The corners overlap the edges, and only one of them can answer.
    .occlude()
    .cursor(cursor)
    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
        cx.stop_propagation();
        window.start_window_resize(edge);
    })
}

impl RenderOnce for WindowFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let filled = StyleRefinement::default().size_full();
        let Decorations::Client { tiling } = window.window_decorations() else {
            if window.client_inset().is_some() {
                window.set_client_inset(px(0.));
            }
            return div().size_full().child((self.content)(filled));
        };
        // The width does not change with the tiling: the system applies it per side.
        window.set_client_inset(SHADOW);
        let radii = Self::corner_radii(window, cx);
        window.set_client_corner_radii(radii);

        let shadow = |y: f32, blur: f32| BoxShadow {
            color: black().opacity(0.15),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        };
        let line = |tiled: bool| if tiled { px(0.) } else { px(1.) };
        let style = filled
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .border_t(line(tiling.top))
            .border_r(line(tiling.right))
            .border_b(line(tiling.bottom))
            .border_l(line(tiling.left))
            .border_color(cx.theme().colors.border)
            // Small enough to fit in the space around the frame.
            .shadow(vec![shadow(2., 6.), shadow(0., 2.)]);

        let handles = window
            .is_resizable()
            .then(|| resize_edges(tiling))
            .into_iter()
            .flatten()
            .map(|(edge, cursor)| resize_handle(edge, cursor));
        let edges = insets(tiling);
        div()
            .relative()
            .size_full()
            .pt(edges.top)
            .pr(edges.right)
            .pb(edges.bottom)
            .pl(edges.left)
            .children(handles)
            .child(
                div()
                    .relative()
                    .size_full()
                    // Keeps the corners that resize from reaching under the content.
                    .occlude()
                    .child((self.content)(style)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, Modifiers, MouseDownEvent, Render, TestAppContext, VisualTestContext, size,
    };

    use super::*;
    use crate::{Sheet, Side, Toast, app_root, components::testing::click};

    const HANDLES: [&str; 8] = [
        "ruxtui-window-frame-Top",
        "ruxtui-window-frame-Bottom",
        "ruxtui-window-frame-Left",
        "ruxtui-window-frame-Right",
        "ruxtui-window-frame-TopLeft",
        "ruxtui-window-frame-TopRight",
        "ruxtui-window-frame-BottomLeft",
        "ruxtui-window-frame-BottomRight",
    ];
    const CONTENT: &str = "content";

    #[derive(Default)]
    struct Page {
        presses: usize,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let press = cx.listener(|page: &mut Self, _: &MouseDownEvent, _, _| page.presses += 1);
            WindowFrame::new(
                app_root(cx)
                    .debug_selector(|| CONTENT.into())
                    .on_mouse_down(MouseButton::Left, press),
            )
        }
    }

    /// An 800px by 600px window.
    fn open(cx: &mut TestAppContext, decorations: Decorations) -> &mut VisualTestContext {
        cx.update(|cx| crate::init(cx).unwrap());
        let (_, cx) = cx.add_window_view(|_, _| Page::default());
        cx.simulate_resize(size(px(800.), px(600.)));
        decorate(cx, decorations);
        cx
    }

    fn decorate(cx: &mut VisualTestContext, decorations: Decorations) {
        let window = cx.update(|window, _| window.window_handle());
        cx.simulate_window_decorations_change(window, decorations);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn client(tiling: Tiling) -> Decorations {
        Decorations::Client { tiling }
    }

    fn painted(cx: &mut VisualTestContext) -> Vec<&'static str> {
        HANDLES
            .into_iter()
            .filter(|handle| cx.debug_bounds(handle).is_some())
            .collect()
    }

    fn bounds(left: f32, top: f32, right: f32, bottom: f32) -> Bounds<Pixels> {
        Bounds::from_corners(point(px(left), px(top)), point(px(right), px(bottom)))
    }

    fn radii(cx: &mut VisualTestContext) -> Corners<Pixels> {
        cx.update(|window, cx| WindowFrame::corner_radii(window, cx))
    }

    #[gpui::test]
    fn does_nothing_where_the_system_draws_the_frame(cx: &mut TestAppContext) {
        let cx = open(cx, Decorations::Server);
        let whole = bounds(0., 0., 800., 600.);
        assert_eq!(cx.debug_bounds(CONTENT), Some(whole));
        assert!(painted(cx).is_empty());
        assert_eq!(radii(cx), Corners::default());
        assert_eq!(cx.update(|window, _| window.client_inset()), None);
    }

    #[gpui::test]
    fn frames_a_free_window(cx: &mut TestAppContext) {
        let cx = open(cx, client(Tiling::default()));
        let inside = bounds(12., 12., 788., 588.);
        assert_eq!(cx.debug_bounds(CONTENT), Some(inside));
        assert_eq!(cx.update(|window, _| content_bounds(window)), inside);
        assert_eq!(painted(cx), HANDLES);
        assert_eq!(radii(cx), Corners::all(px(10.)));
        assert_eq!(cx.update(|window, _| window.client_inset()), Some(SHADOW));
    }

    #[gpui::test]
    fn a_maximized_window_has_no_frame(cx: &mut TestAppContext) {
        let cx = open(cx, client(Tiling::tiled()));
        let whole = bounds(0., 0., 800., 600.);
        assert_eq!(cx.debug_bounds(CONTENT), Some(whole));
        assert!(painted(cx).is_empty());
        assert_eq!(radii(cx), Corners::default());
    }

    #[gpui::test]
    fn a_tiled_window_keeps_the_free_edges(cx: &mut TestAppContext) {
        let left_half = Tiling {
            right: false,
            ..Tiling::tiled()
        };
        let cx = open(cx, client(left_half));
        let inside = bounds(0., 0., 788., 600.);
        assert_eq!(cx.debug_bounds(CONTENT), Some(inside));
        assert_eq!(painted(cx), ["ruxtui-window-frame-Right"]);

        let top_only = Tiling {
            top: true,
            ..Tiling::default()
        };
        decorate(cx, client(top_only));
        let radii = radii(cx);
        assert_eq!((radii.top_left, radii.top_right), (px(0.), px(0.)));
        assert_eq!((radii.bottom_left, radii.bottom_right), (px(10.), px(10.)));
    }

    #[gpui::test]
    fn follows_the_desktop_when_it_takes_the_frame_back(cx: &mut TestAppContext) {
        let cx = open(cx, client(Tiling::default()));
        decorate(cx, Decorations::Server);
        assert_eq!(cx.update(|window, _| window.client_inset()), Some(px(0.)));
        assert_eq!(
            cx.update(|window, _| content_bounds(window)),
            bounds(0., 0., 800., 600.)
        );
    }

    #[gpui::test]
    fn a_press_on_an_edge_does_not_reach_the_content(cx: &mut TestAppContext) {
        let cx = open(cx, client(Tiling::default()));
        let page = cx.update(|window, _| window.root::<Page>().flatten().unwrap());
        // The middle of a corner is already inside the frame.
        for handle in &HANDLES[..4] {
            click(cx, handle);
        }
        cx.simulate_click(point(px(4.), px(4.)), Modifiers::default());
        assert_eq!(page.read_with(cx, |page, _| page.presses), 0);
        // The corners do not reach under the content.
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
        assert_eq!(page.read_with(cx, |page, _| page.presses), 1);
    }

    struct Covered;

    impl Render for Covered {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            WindowFrame::new(
                app_root(cx).child(Sheet::new("sheet", "Settings").open(true).side(Side::Right)),
            )
        }
    }

    #[gpui::test]
    fn sheets_and_toasts_stay_inside_the_frame(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::init(cx).unwrap();
            cx.set_reduce_motion(true);
        });
        let (_, cx) = cx.add_window_view(|_, _| Covered);
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| Toast::new("Saved").show(window, cx));
        decorate(cx, client(Tiling::default()));
        let sheet = cx.debug_bounds("ruxtui-sheet").expect("painted");
        assert_eq!((sheet.top(), sheet.right()), (px(12.), px(788.)));
        assert_eq!(sheet.bottom(), px(588.));
        let toast = cx.debug_bounds("ruxtui-toast-0").expect("painted");
        assert_eq!((toast.right(), toast.bottom()), (px(764.), px(564.)));
    }

    #[test]
    fn cursors_point_the_way_the_window_grows() {
        let cursor = |edge| {
            resize_edges(Tiling::default())
                .into_iter()
                .find(|(other, _)| *other == edge)
                .map(|(_, cursor)| cursor)
        };
        for (edge, expected) in [
            (ResizeEdge::Top, CursorStyle::ResizeUpDown),
            (ResizeEdge::Right, CursorStyle::ResizeLeftRight),
            (ResizeEdge::TopLeft, CursorStyle::ResizeUpLeftDownRight),
            (ResizeEdge::BottomRight, CursorStyle::ResizeUpLeftDownRight),
            (ResizeEdge::TopRight, CursorStyle::ResizeUpRightDownLeft),
            (ResizeEdge::BottomLeft, CursorStyle::ResizeUpRightDownLeft),
        ] {
            assert_eq!(cursor(edge), Some(expected), "{edge:?}");
        }
    }
}
