use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, prelude::*,
};

use crate::app_root;

struct Host<F>(F);

impl<F: Fn() -> AnyElement + 'static> Render for Host<F> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(cx).flex().items_start().child(
            div()
                .flex_none()
                .debug_selector(|| "subject".into())
                .child((self.0)()),
        )
    }
}

/// Draws an element at its natural size in a test window.
pub(crate) fn draw<E: IntoElement>(
    cx: &mut TestAppContext,
    build: impl Fn() -> E + 'static,
) -> &mut VisualTestContext {
    cx.update(|cx| crate::init(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Host(move || build().into_any_element()));
    cx
}

/// Width and height of the element passed to [`draw`].
pub(crate) fn measure(cx: &mut VisualTestContext) -> (f32, f32) {
    size_of(cx, "subject")
}

pub(crate) fn size_of(cx: &mut VisualTestContext, selector: &'static str) -> (f32, f32) {
    let size = cx.debug_bounds(selector).expect("painted").size;
    (size.width.into(), size.height.into())
}
