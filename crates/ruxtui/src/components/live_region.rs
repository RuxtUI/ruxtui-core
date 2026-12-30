use std::panic::Location;

use gpui::{
    App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    Role, SharedString, Stateful, StyleRefinement, Styled, Window,
    accesskit::{Live, Node},
    div,
    prelude::*,
};

/// Text that screen readers announce when it changes, without moving the focus.
///
/// Use it for news the user did not ask for, such as "3 results" or "Saved". Render
/// it always, with empty text while there is nothing to say. The same text twice in a
/// row is announced once.
///
/// [`Styled`] methods adjust the text, for example `.text_sm()`.
///
/// ```
/// # use ruxtui::LiveRegion;
/// let found = 3;
/// LiveRegion::new("results", format!("{found} results"));
/// ```
pub struct LiveRegion {
    base: Stateful<Div>,
    text: SharedString,
    live: Live,
}

impl LiveRegion {
    /// Creates a region that waits for the current speech to end. The `id` must be
    /// unique in the window and stay the same between frames.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self::around(id, text.clone(), div().child(text))
    }

    /// Announces `text` for content that already shows it.
    pub(super) fn around(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        content: Div,
    ) -> Self {
        Self {
            base: content.id(id).role(Role::Status),
            text: text.into(),
            live: Live::Polite,
        }
    }

    /// Interrupts the current speech. Keep it for what cannot wait, such as an error
    /// that stops the task.
    pub fn assertive(self) -> Self {
        self.politeness(Live::Assertive)
    }

    pub(super) fn politeness(mut self, live: Live) -> Self {
        self.live = live;
        self
    }
}

impl Styled for LiveRegion {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

/// GPUI has no builder for AccessKit's `live` property. This element is a `div` that
/// also writes it.
impl Element for LiveRegion {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.base)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.base.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.base.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.base
            .prepaint(id, inspector_id, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.base
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.base.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut Node) {
        self.base.write_a11y_info(node);
        node.set_live(self.live);
        // AccessKit announces the value on macOS, and the label on Windows and Linux.
        // An empty label would still raise an event on Windows.
        if !self.text.is_empty() {
            node.set_label(self.text.to_string());
            node.set_value(self.text.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure};

    fn node(region: LiveRegion) -> Node {
        let mut node = Node::new(region.a11y_role().expect("in the accessibility tree"));
        region.write_a11y_info(&mut node);
        node
    }

    #[test]
    fn announces_its_text_on_every_platform() {
        let node = node(LiveRegion::new("status", "Saved"));
        assert_eq!(node.role(), Role::Status);
        assert_eq!(node.live(), Some(Live::Polite));
        assert_eq!((node.label(), node.value()), (Some("Saved"), Some("Saved")));
    }

    #[test]
    fn interrupts_only_on_request() {
        let node = node(LiveRegion::new("status", "Disk full").assertive());
        assert_eq!(node.live(), Some(Live::Assertive));
    }

    #[test]
    fn says_nothing_without_text() {
        let node = node(LiveRegion::new("status", ""));
        assert_eq!((node.label(), node.value()), (None, None));
    }

    #[gpui::test]
    fn shows_its_text_and_takes_styles(cx: &mut TestAppContext) {
        let cx = draw(cx, || LiveRegion::new("status", "Saved").pt(px(4.)));
        let (width, height) = measure(cx);
        assert!(width > 0.);
        assert_eq!(height, 24.);

        cx.simulate_accessibility_activation();
        let tree = cx.update(|window, _| window.debug_a11y_tree_json());
        assert!(tree.expect("active").contains("\"label\": \"Saved\""));
    }
}
