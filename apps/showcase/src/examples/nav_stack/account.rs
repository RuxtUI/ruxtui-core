use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Icon, IconName, Item, ItemVariant, NavStack, Switch, tokens::space};

#[derive(Default)]
pub struct Example {
    /// Names of the pages over the first one.
    opened: Vec<&'static str>,
    codes: bool,
}

impl Example {
    fn link(
        &self,
        title: &'static str,
        description: &'static str,
        icon: IconName,
        cx: &mut Context<Self>,
    ) -> Item {
        Item::new(title, title)
            .description(description)
            .icon(icon)
            .variant(ItemVariant::Outline)
            .child(Icon::new(IconName::ChevronRight))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.opened.push(title);
                cx.notify();
            }))
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let page = div().flex().flex_col().gap(space::SM);
        let page = match self.opened.last() {
            None => page
                .child(self.link("Profile", "Name and picture", IconName::User, cx))
                .child(self.link("Security", "Password and codes", IconName::Lock, cx)),
            Some(&"Security") => page
                .child(self.link("Devices", "3 with access", IconName::Laptop, cx))
                .child(
                    Switch::new("codes", "Ask for a code on new devices")
                        .checked(self.codes)
                        .on_change(cx.listener(|this, codes, _, cx| {
                            this.codes = *codes;
                            cx.notify();
                        })),
                ),
            Some(&"Devices") => page
                .child(Item::new("desk", "Desk computer").description("Active now"))
                .child(Item::new("laptop", "Laptop").description("Yesterday"))
                .child(Item::new("phone", "Phone").description("Last week")),
            Some(_) => page.child(Item::new("name", "Ana Souza").description("ana@example.com")),
        };
        div().w_full().max_w(px(380.)).h(px(240.)).child(
            NavStack::new("account", ["Account"].iter().chain(&self.opened).copied())
                .on_back(move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.opened.pop();
                        cx.notify();
                    });
                })
                .child(page),
        )
    }
}
