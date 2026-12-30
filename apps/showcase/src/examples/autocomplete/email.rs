use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use ruxtui::{Autocomplete, Input};

const DOMAINS: [&str; 4] = ["gmail.com", "icloud.com", "outlook.com", "proton.me"];

pub struct Example {
    email: Entity<Input>,
    _changes: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| Input::new("Email", cx).placeholder("name@example.com"));
        Self {
            _changes: cx.observe(&email, |_, _, cx| cx.notify()),
            email,
        }
    }

    fn addresses(&self, cx: &Context<Self>) -> Vec<String> {
        let email = self.email.read(cx).value();
        let (name, typed) = email.split_once('@').unwrap_or((email, ""));
        if name.is_empty() {
            return Vec::new();
        }
        DOMAINS
            .iter()
            .filter(|domain| domain.starts_with(typed))
            .map(|domain| format!("{name}@{domain}"))
            .collect()
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(280.)).child(
            Autocomplete::new(self.email.clone())
                .suggestions(self.addresses(cx))
                .filter(false),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_domain_follows_the_name(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("ana@p");
        cx.simulate_keystrokes("down enter");
        let email = example.read_with(cx, |example, cx| example.email.read(cx).value().clone());
        assert_eq!(email, "ana@proton.me");
    }
}
