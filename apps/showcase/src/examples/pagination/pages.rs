use gpui::{Context, IntoElement, Render, Window};
use ruxtui::Pagination;

pub struct Example {
    page: usize,
}

impl Default for Example {
    fn default() -> Self {
        Self { page: 1 }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Pagination::new("pages", "Invoices")
            .page(self.page)
            .count(12)
            .on_change(cx.listener(|this, page: &usize, _, cx| {
                this.page = *page;
                cx.notify();
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn goes_to_a_page(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 3);
        assert_eq!(example.read_with(cx, |example, _| example.page), 3);
    }
}
