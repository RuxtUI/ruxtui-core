use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, IntoElement, ParentElement, Rems, RenderOnce,
    Role, SharedString, Stateful, StyleRefinement, Styled, Window, div, prelude::*, rems,
};

use super::{Button, ButtonVariant, Icon, IconName, Tooltip};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

const HEIGHT: Rems = rems(1.75);
/// Leaves room in the bar for the focus ring around a clickable item.
const ITEM_HEIGHT: Rems = rems(1.25);
/// Keeps a short label wide enough to hit with the pointer.
const ITEM_MIN_WIDTH: Rems = rems(1.5);
const ITEM_PADDING: Rems = rems(0.375);
const ICON_SIZE: Rems = rems(0.875);

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One piece of information in a [`StatusBar`].
///
/// It is plain text, which Tab skips. With [`on_click`](Self::on_click) it is a button.
///
/// ```
/// # use ruxtui::{IconName, StatusBarItem};
/// StatusBarItem::new("encoding", "UTF-8");
/// StatusBarItem::new("branch", "main")
///     .icon(IconName::GitBranch)
///     .tooltip("Switch branch")
///     .on_click(|_, _window, _cx| println!("open the branch picker"));
/// ```
pub struct StatusBarItem {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl StatusBarItem {
    /// Creates a plain text. The `id` must be unique in the status bar and stay the same
    /// when the label changes.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            tooltip: None,
            on_click: None,
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows a hint on hover and, when the item is a button, on keyboard focus. Do not
    /// put essential information here.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Makes it a button, called on click, or on Enter or Space while focused.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Icon and label, which is cut when there is no room for it.
    fn content(icon: Option<IconName>, label: SharedString) -> Stateful<Div> {
        div()
            .id("content")
            .flex()
            .items_center()
            .gap(space::XS)
            .min_w_0()
            .children(icon.map(|icon| Icon::new(icon).size(ICON_SIZE)))
            .child(div().min_w_0().truncate().child(label))
    }

    fn render(self, bar: &ElementId, cx: &App) -> Div {
        let colors = &cx.theme().colors;
        let id: ElementId = (ElementId::from((bar.clone(), "item")), self.id.to_string()).into();
        let group = SharedString::from(format!("ruxtui-status-bar-{bar}-{}", self.id));
        let selector = format!("ruxtui-status-bar-item-{}", self.id);
        let tooltip_id = (id.clone(), "tooltip");

        let control = match self.on_click {
            Some(on_click) => {
                let foreground = colors.foreground;
                // The muted text misses AA on the hover fill, so it gets darker with it.
                let content = Self::content(self.icon, self.label.clone())
                    .text_color(colors.muted_foreground)
                    .group_hover(group.clone(), move |style| style.text_color(foreground));
                Button::new(id, self.label)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Sm)
                    .h(ITEM_HEIGHT)
                    .min_w(ITEM_MIN_WIDTH)
                    .flex_shrink_1()
                    .px(ITEM_PADDING)
                    .text_token(text::XS)
                    .font_weight(weight::REGULAR)
                    .on_click(on_click)
                    .child(content)
                    .into_any_element()
            }
            None => div()
                .id(id)
                .role(Role::Label)
                .aria_value(self.label.clone())
                .flex()
                .items_center()
                .h(ITEM_HEIGHT)
                .px(ITEM_PADDING)
                // As wide as a button, which has a border.
                .border_1()
                .border_color(gpui::transparent_black())
                .child(Self::content(self.icon, self.label))
                .into_any_element(),
        };
        // A column lets the control shrink below the width of its text, which a row
        // would not do through the wrapper of the tooltip.
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .group(group)
            .debug_selector(move || selector)
            .child(match self.tooltip {
                Some(hint) => Tooltip::new(tooltip_id, hint)
                    .child(control)
                    .into_any_element(),
                None => control,
            })
    }
}

enum Part {
    Item(StatusBarItem),
    Content(AnyElement),
}

/// Thin bar at the bottom of a window, with the state of the application.
///
/// It fills the width of its container. When it is narrow, the text at the start is cut
/// with an ellipsis, and what is at the end keeps its size.
///
/// The bar is not a live region: a screen reader does not read its text each time it
/// changes. For news that must be read, add a [`LiveRegion`](super::LiveRegion) with
/// [`content`](Self::content).
///
/// [`Styled`] methods adjust the bar, for example `.bg(...)`.
///
/// ```
/// # use gpui::{Styled, px};
/// # use ruxtui::{IconName, Progress, StatusBar, StatusBarItem};
/// StatusBar::new("status", "Editor status")
///     .item(StatusBarItem::new("branch", "main").icon(IconName::GitBranch))
///     .end()
///     .content(Progress::new("indexing", "Indexing").value(60.).w(px(64.)))
///     .item(StatusBarItem::new("position", "Ln 12, Col 4"));
/// ```
#[derive(IntoElement)]
pub struct StatusBar {
    id: ElementId,
    label: SharedString,
    start: Vec<Part>,
    end: Vec<Part>,
    at_end: bool,
    style: StyleRefinement,
}

impl StatusBar {
    /// Creates an empty bar. Screen readers announce `label`. The `id` must be unique in
    /// the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            start: Vec::new(),
            end: Vec::new(),
            at_end: false,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an item.
    pub fn item(self, item: StatusBarItem) -> Self {
        self.part(Part::Item(item))
    }

    /// Adds any element, such as a [`Spinner`](super::Spinner) or a
    /// [`Progress`](super::Progress) with a set width.
    pub fn content(self, content: impl IntoElement) -> Self {
        self.part(Part::Content(content.into_any_element()))
    }

    /// Puts what is added after this at the far end.
    pub fn end(mut self) -> Self {
        self.at_end = true;
        self
    }

    fn part(mut self, part: Part) -> Self {
        if self.at_end {
            self.end.push(part);
        } else {
            self.start.push(part);
        }
        self
    }
}

impl Styled for StatusBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One end of the bar. The padding leaves room for the focus ring of its first and last
/// items.
fn side(parts: Vec<Part>, bar: &ElementId, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .h_full()
        .gap(space::XS)
        .px(space::XS)
        .children(parts.into_iter().map(|part| match part {
            Part::Item(item) => item.render(bar, cx),
            Part::Content(content) => div().flex().flex_col().min_w_0().child(content),
        }))
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let start = side(self.start, &self.id, cx)
            .debug_selector(|| "ruxtui-status-bar-start".into())
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis();
        let end = side(self.end, &self.id, cx)
            .debug_selector(|| "ruxtui-status-bar-end".into())
            .flex_none();
        let colors = &cx.theme().colors;
        let mut bar = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .h(HEIGHT)
            .border_t_1()
            .border_color(colors.border)
            .bg(colors.background)
            .text_color(colors.muted_foreground)
            .text_token(text::XS)
            .whitespace_nowrap()
            .child(start)
            .child(end);
        bar.style().refine(&self.style);
        bar
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::{
        LiveRegion, Progress, Spinner, Theme,
        components::testing::{click, draw, measure, press, size_of},
    };

    const BRANCH: &str = "ruxtui-status-bar-item-branch";
    const POSITION: &str = "ruxtui-status-bar-item-position";
    const ENCODING: &str = "ruxtui-status-bar-item-encoding";
    const PATH: &str = "ruxtui-status-bar-item-path";

    fn bar(clicks: &Rc<Cell<usize>>) -> StatusBar {
        let clicks = clicks.clone();
        StatusBar::new("status", "Editor status")
            .item(
                StatusBarItem::new("branch", "main")
                    .icon(IconName::GitBranch)
                    .tooltip("Switch branch")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
            .item(StatusBarItem::new("path", "src/components/status_bar.rs"))
            .end()
            .item(StatusBarItem::new("position", "Ln 12, Col 4").tooltip("Cursor"))
            .item(StatusBarItem::new("encoding", "UTF-8").on_click(|_, _, _| {}))
    }

    fn draw_bar(cx: &mut TestAppContext, width: f32) -> (&mut VisualTestContext, Rc<Cell<usize>>) {
        let clicks = Rc::new(Cell::new(0));
        let seen = clicks.clone();
        let cx = draw(cx, move || div().w(px(width)).child(bar(&seen)));
        // The tooltip and the hover state need a second frame.
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        (cx, clicks)
    }

    fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(selector).expect("painted")
    }

    fn tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("active")
    }

    fn tooltip_is_open(cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds("ruxtui-tooltip").is_some()
    }

    #[gpui::test]
    fn is_thin_and_has_two_ends(cx: &mut TestAppContext) {
        let (cx, _) = draw_bar(cx, 600.);
        assert_eq!(measure(cx), (600., 28.));
        let subject = bounds(cx, "subject");
        let branch = bounds(cx, BRANCH);
        let encoding = bounds(cx, ENCODING);
        assert_eq!(branch.left() - subject.left(), px(4.));
        assert_eq!(subject.right() - encoding.right(), px(4.));
        assert!(bounds(cx, PATH).right() < bounds(cx, POSITION).left());
        for item in [BRANCH, PATH, POSITION, ENCODING] {
            assert_eq!(size_of(cx, item).1, 20., "{item}");
        }
    }

    #[gpui::test]
    fn cuts_the_text_at_the_start_first(cx: &mut TestAppContext) {
        let (cx, _) = draw_bar(cx, 600.);
        let widths = [BRANCH, PATH, POSITION, ENCODING].map(|item| size_of(cx, item).0);

        let (narrow, _) = draw_bar(&mut cx.cx, 240.);
        let [branch, path, position, encoding] =
            [BRANCH, PATH, POSITION, ENCODING].map(|item| size_of(narrow, item).0);
        assert_eq!([position, encoding], [widths[2], widths[3]]);
        assert!(branch < widths[0], "{branch}");
        assert!(path < widths[1], "{path}");
        assert!(bounds(narrow, PATH).right() <= bounds(narrow, POSITION).left());
        assert_eq!(size_of(narrow, "subject").1, 28.);
    }

    #[gpui::test]
    fn cuts_text_passed_as_content(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(200.)).child(
                StatusBar::new("status", "Status")
                    .content(
                        div()
                            .debug_selector(|| "news".into())
                            .child(LiveRegion::new("news", "Build failed ".repeat(10))),
                    )
                    .end()
                    .item(StatusBarItem::new("encoding", "UTF-8")),
            )
        });
        let news = bounds(cx, "news");
        assert!(news.right() <= bounds(cx, ENCODING).left());
        assert_eq!(news.size.height, px(16.));
    }

    #[gpui::test]
    fn holds_other_elements_at_their_size(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(400.)).child(
                StatusBar::new("status", "Status")
                    .content(Spinner::new("busy", "Indexing"))
                    .end()
                    .content(
                        div()
                            .debug_selector(|| "progress".into())
                            .child(Progress::new("done", "Indexing").value(60.).w(px(64.))),
                    ),
            )
        });
        assert_eq!(size_of(cx, "progress"), (64., 4.));
        assert_eq!(size_of(cx, "ruxtui-status-bar-end").0, 72.);
        assert_eq!(measure(cx).1, 28.);
    }

    #[gpui::test]
    fn tab_stops_only_at_clickable_items(cx: &mut TestAppContext) {
        let (cx, clicks) = draw_bar(cx, 600.);
        press(cx, "tab enter");
        assert_eq!(clicks.get(), 1);
        press(cx, "space");
        assert_eq!(clicks.get(), 2);

        // The two plain texts are skipped, so two Tabs come back to the branch.
        press(cx, "tab tab enter");
        assert_eq!(clicks.get(), 3);
        press(cx, "shift-tab shift-tab enter");
        assert_eq!(clicks.get(), 4);
    }

    #[gpui::test]
    fn clicks_only_where_there_is_something_to_do(cx: &mut TestAppContext) {
        let (cx, clicks) = draw_bar(cx, 600.);
        click(cx, BRANCH);
        assert_eq!(clicks.get(), 1);
        click(cx, PATH);
        click(cx, POSITION);
        assert_eq!(clicks.get(), 1);
    }

    #[gpui::test]
    fn shows_the_tooltip_on_hover_and_keyboard_focus(cx: &mut TestAppContext) {
        let (cx, _) = draw_bar(cx, 600.);
        assert!(!tooltip_is_open(cx));
        for item in [BRANCH, POSITION] {
            let center = bounds(cx, item).center();
            cx.simulate_mouse_move(center, None, Modifiers::default());
            assert!(tooltip_is_open(cx), "{item}");
            cx.simulate_mouse_move(gpui::point(px(500.), px(500.)), None, Modifiers::default());
            assert!(!tooltip_is_open(cx), "{item}");
        }
        press(cx, "tab");
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(tooltip_is_open(cx));
    }

    #[gpui::test]
    fn names_buttons_and_texts_without_announcing_changes(cx: &mut TestAppContext) {
        let (cx, _) = draw_bar(cx, 600.);
        let tree = tree(cx);
        for expected in [
            "\"label\": \"Editor status\"",
            "\"label\": \"main\"",
            "\"value\": \"Ln 12, Col 4\"",
        ] {
            assert!(tree.contains(expected), "{expected}: {tree}");
        }
        assert!(!tree.contains("\"role\": \"Status\""), "{tree}");
    }

    #[gpui::test]
    fn draws_in_both_themes_and_takes_styles(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(300.)).child(
                StatusBar::new("status", "Status")
                    .h(px(24.))
                    .item(StatusBarItem::new("branch", "main").on_click(|_, _, _| {})),
            )
        });
        assert_eq!(measure(cx).1, 24.);
        cx.update(|_, cx| Theme::dark().apply(cx));
        cx.run_until_parked();
        let center = bounds(cx, BRANCH).center();
        cx.simulate_mouse_move(center, None, Modifiers::default());
        assert_eq!(measure(cx).1, 24.);
    }
}
