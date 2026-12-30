use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, rems,
};

use super::{Button, ButtonVariant, Icon, IconName};

/// Up to this many pages, every number shows.
const ALL_VISIBLE: usize = 7;

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Buttons that move through the pages of a list.
///
/// It is controlled: the caller keeps the page, which starts at 1, and updates it
/// in [`on_change`](Self::on_change). Long lists hide the pages far from the
/// current one.
///
/// ```
/// # use ruxtui::Pagination;
/// Pagination::new("pages", "Invoices")
///     .page(3)
///     .count(12)
///     .on_change(|page, _window, _cx| println!("{page}"));
/// ```
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    label: SharedString,
    page: usize,
    count: usize,
    on_change: Option<ChangeHandler>,
}

impl Pagination {
    /// Creates a pagination with one page. Screen readers announce `label`. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            page: 1,
            count: 1,
            on_change: None,
        }
    }

    /// Sets the current page, starting at 1.
    pub fn page(mut self, page: usize) -> Self {
        self.page = page;
        self
    }

    /// Sets how many pages there are.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// Called with the page the user chose.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// Pages to show. `None` stands for the hidden ones.
fn visible_pages(page: usize, count: usize) -> Vec<Option<usize>> {
    if count <= ALL_VISIBLE {
        return (1..=count).map(Some).collect();
    }
    // Five in a row, so that the buttons do not move near the ends.
    let (start, end) = if page <= 4 {
        (1, 5)
    } else if page + 3 >= count {
        (count - 4, count)
    } else {
        (page - 1, page + 1)
    };
    let mut pages = Vec::new();
    if start > 1 {
        pages.extend([Some(1), None]);
    }
    pages.extend((start..=end).map(Some));
    if end < count {
        pages.extend([None, Some(count)]);
    }
    pages
}

impl RenderOnce for Pagination {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { page, count, .. } = self;
        let on_change = self.on_change;
        let go_to = |button: Button, target: usize| {
            let on_change = on_change.clone();
            button.on_click(move |_, window, cx| {
                if let Some(on_change) = &on_change
                    && target != page
                {
                    on_change(&target, window, cx);
                }
            })
        };
        let step = |id: &'static str, label: &'static str, icon| {
            Button::icon_only(id, label, icon).variant(ButtonVariant::Ghost)
        };

        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.label)
            .flex()
            .items_center()
            .gap(rems(0.125))
            .child(go_to(
                step("previous", "Previous page", IconName::ChevronLeft).disabled(page <= 1),
                page.saturating_sub(1),
            ))
            .children(visible_pages(page, count).into_iter().map(|visible| {
                let Some(number) = visible else {
                    return div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(rems(2.))
                        .child(Icon::new(IconName::Ellipsis))
                        .into_any_element();
                };
                let (label, variant) = if number == page {
                    (
                        format!("Page {number}, current page"),
                        ButtonVariant::Outline,
                    )
                } else {
                    (format!("Page {number}"), ButtonVariant::Ghost)
                };
                let button = Button::new(number, label)
                    .variant(variant)
                    .min_w(rems(2.))
                    .child(number.to_string());
                go_to(button, number).into_any_element()
            }))
            .child(go_to(
                step("next", "Next page", IconName::ChevronRight).disabled(page >= count),
                page + 1,
            ))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, press};

    fn shown(page: usize, count: usize) -> String {
        let name = |page: Option<usize>| page.map_or("...".into(), |page| page.to_string());
        let pages = visible_pages(page, count).into_iter().map(name);
        pages.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn hides_the_pages_far_from_the_current_one() {
        assert_eq!(shown(1, 0), "");
        assert_eq!(shown(2, 7), "1 2 3 4 5 6 7");
        assert_eq!(shown(4, 12), "1 2 3 4 5 ... 12");
        assert_eq!(shown(5, 12), "1 ... 4 5 6 ... 12");
        assert_eq!(shown(8, 12), "1 ... 7 8 9 ... 12");
        assert_eq!(shown(9, 12), "1 ... 8 9 10 11 12");
        assert_eq!(shown(99, 12), "1 ... 8 9 10 11 12");
    }

    #[gpui::test]
    fn moves_with_the_keyboard_and_stops_at_the_ends(cx: &mut TestAppContext) {
        let pages = Rc::new(RefCell::new(vec![1]));
        let log = pages.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let page = *log.borrow().last().unwrap();
            Pagination::new("pages", "Invoices")
                .page(page)
                .count(3)
                .on_change(move |page, window, _| {
                    log.borrow_mut().push(*page);
                    window.refresh();
                })
        });
        // "Previous" is disabled, so the first stop is the current page.
        press(cx, "tab enter tab enter tab tab enter");
        assert_eq!(*pages.borrow(), [1, 2, 3]);
        press(cx, "shift-tab shift-tab shift-tab enter");
        assert_eq!(pages.borrow().last(), Some(&1));
    }
}
