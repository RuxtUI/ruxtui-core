use std::collections::HashMap;

use gpui::{
    AnyView, AnyWindowHandle, App, AppContext as _, Bounds, Context, Global, IntoElement,
    ParentElement, Pixels, Render, Result, SharedString, Size, Styled, Subscription, Task, Window,
    WindowBounds, WindowId, WindowKind, WindowOptions, div, point, px, size,
};

use super::{TitleBar, WindowFrame};
use crate::app_root;

/// Distance to the corner of the window it belongs to.
const MARGIN: Pixels = px(24.);

struct OpenWindow {
    handle: AnyWindowHandle,
    parent: WindowId,
}

struct ToolWindows {
    open: HashMap<SharedString, OpenWindow>,
    _closed: Subscription,
}

impl Global for ToolWindows {}

impl ToolWindows {
    fn get(cx: &mut App) -> &mut Self {
        if !cx.has_global::<Self>() {
            let closed = cx.on_window_closed(Self::on_window_closed);
            cx.set_global(Self {
                open: HashMap::new(),
                _closed: closed,
            });
        }
        cx.global_mut::<Self>()
    }

    /// Forgets a closed window and closes the ones that belong to it.
    fn on_window_closed(cx: &mut App, closed: WindowId) {
        let open = &mut cx.global_mut::<Self>().open;
        open.retain(|_, window| window.handle.window_id() != closed);
        let orphans: Vec<_> = open
            .extract_if(|_, window| window.parent == closed)
            .collect();
        for (_, window) in orphans {
            // Only fails if it has just been closed.
            let _ = window
                .handle
                .update(cx, |_, window, _| window.remove_window());
        }
    }
}

/// Small window with tools for another one, such as a palette of colors or an inspector.
///
/// It has the title bar of the library, does not minimize, and closes together with the
/// window that opened it. Opening the same `id` again brings the window to the front
/// instead of opening another.
///
/// macOS and Linux keep it above the window that opened it. On Windows it can go behind,
/// because GPUI does not have this there yet. The browser has a single window, so there it
/// fails to open.
///
/// ```
/// # use gpui::{App, Context, IntoElement, Render, TaskExt, Window, px, size};
/// # use ruxtui::ToolWindow;
/// struct Palette;
///
/// impl Render for Palette {
///     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
///         "Colors"
///     }
/// }
///
/// fn show_palette(window: &mut Window, cx: &mut App) {
///     ToolWindow::new("palette", "Colors")
///         .size(size(px(240.), px(320.)))
///         .open(window, cx, |_, _| Palette)
///         .detach_and_log_err(cx);
/// }
/// ```
pub struct ToolWindow {
    id: SharedString,
    title: SharedString,
    size: Size<Pixels>,
    resizable: bool,
}

impl ToolWindow {
    /// Describes a window of 280 by 360. The `id` must be unique in the application.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            size: size(px(280.), px(360.)),
            resizable: false,
        }
    }

    /// Sets the size, with the title bar.
    pub fn size(mut self, size: Size<Pixels>) -> Self {
        self.size = size;
        self
    }

    /// Lets the user resize it. It does not get smaller than its first size.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Whether the window with this `id` is open.
    pub fn is_open(id: &str, cx: &App) -> bool {
        cx.try_global::<ToolWindows>()
            .is_some_and(|windows| windows.open.contains_key(id))
    }

    /// Closes the window with this `id`, if it is open.
    pub fn close(id: &str, cx: &mut App) {
        if let Some(window) = ToolWindows::get(cx).open.remove(id) {
            // Only fails if it has just been closed.
            let _ = window
                .handle
                .update(cx, |_, window, _| window.remove_window());
        }
    }

    /// Opens the window near the top right corner of `window`, or brings it to the front.
    /// The task gives an error when the system cannot open it.
    pub fn open<V: Render>(
        self,
        window: &Window,
        cx: &mut App,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    ) -> Task<Result<()>> {
        if let Some(open) = ToolWindows::get(cx).open.get(&self.id) {
            let shown = open.handle;
            return Task::ready(shown.update(cx, |_, window, _| window.activate_window()));
        }
        let parent = window.window_handle().window_id();
        let options = self.options(window.bounds());
        let title = self.title;
        let opening = cx.open_window(options, move |window, cx| {
            let content = cx.new(|cx| build(window, cx)).into();
            cx.new(|_| Frame { title, content })
        });
        cx.spawn(async move |cx| {
            let handle = opening.await?.into();
            cx.update(|cx| {
                let open = OpenWindow { handle, parent };
                ToolWindows::get(cx).open.insert(self.id, open);
            });
            Ok(())
        })
    }

    fn options(&self, parent: Bounds<Pixels>) -> WindowOptions {
        let corner = parent.top_right();
        let origin = point(corner.x - self.size.width - MARGIN, corner.y + MARGIN * 3.);
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, self.size))),
            window_min_size: Some(self.size),
            kind: WindowKind::Floating,
            is_minimizable: false,
            is_resizable: self.resizable,
            ..TitleBar::window_options(self.title.clone())
        }
    }
}

struct Frame {
    title: SharedString,
    content: AnyView,
}

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        WindowFrame::new(
            app_root(cx)
                .flex()
                .flex_col()
                .child(TitleBar::new("title-bar").title(self.title.clone()))
                .child(div().flex_1().min_h_0().child(self.content.clone())),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TaskExt as _, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::draw;

    struct Palette;

    impl Render for Palette {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child("Colors")
        }
    }

    fn open(cx: &mut VisualTestContext, id: &'static str) {
        cx.update(|window, cx| {
            ToolWindow::new(id, "Colors")
                .size(size(px(200.), px(300.)))
                .resizable(true)
                .open(window, cx, |_, _| Palette)
                .detach_and_log_err(cx);
        });
        cx.run_until_parked();
    }

    fn is_open(cx: &mut VisualTestContext, id: &str) -> bool {
        cx.update(|_, cx| ToolWindow::is_open(id, cx))
    }

    #[gpui::test]
    fn the_same_id_opens_one_window(cx: &mut TestAppContext) {
        let cx = draw(cx, div);
        assert!(!is_open(cx, "palette"));
        open(cx, "palette");
        open(cx, "palette");
        assert_eq!(cx.windows().len(), 2);
        open(cx, "layers");
        assert_eq!(cx.windows().len(), 3);
    }

    #[gpui::test]
    fn it_can_open_again_after_it_closes(cx: &mut TestAppContext) {
        let cx = draw(cx, div);
        open(cx, "palette");
        cx.update(|_, cx| ToolWindow::close("palette", cx));
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
        assert!(!is_open(cx, "palette"));
        open(cx, "palette");
        assert!(is_open(cx, "palette"));
    }

    #[gpui::test]
    fn closes_with_the_window_that_opened_it(cx: &mut TestAppContext) {
        let test = cx.clone();
        let cx = draw(cx, div);
        open(cx, "palette");
        cx.update(|window, _| window.remove_window());
        test.run_until_parked();
        assert!(test.windows().is_empty());
    }

    #[test]
    fn opens_near_the_corner_of_the_other_window() {
        let parent = Bounds::new(point(px(100.), px(50.)), size(px(1000.), px(700.)));
        let options = ToolWindow::new("palette", "Colors").options(parent);
        let bounds = options.window_bounds.unwrap().get_bounds();
        assert_eq!(bounds.top_right(), point(px(1076.), px(122.)));
        assert!(!options.is_minimizable && !options.is_resizable);
    }
}
