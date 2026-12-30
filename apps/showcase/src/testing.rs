use gpui::{
    AppContext as _, Context, Entity, IntoElement, KeyUpEvent, Keystroke, ParentElement, Render,
    TestAppContext, VisualTestContext, Window,
};
use ruxtui::app_root;

struct Host<V>(Entity<V>);

impl<V: Render> Render for Host<V> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(cx).child(self.0.clone())
    }
}

pub fn open<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Context<V>) -> V,
) -> (Entity<V>, &mut VisualTestContext) {
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let view = cx.new(build);
    let host = view.clone();
    let (_, cx) = cx.add_window_view(|_, _| Host(host));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

/// Moves forward by `tabs` controls and activates the one it lands on.
pub fn activate(cx: &mut VisualTestContext, tabs: usize) {
    for _ in 0..tabs {
        cx.simulate_keystrokes("tab");
    }
    cx.simulate_keystrokes("space");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("space").unwrap(),
    });
}
