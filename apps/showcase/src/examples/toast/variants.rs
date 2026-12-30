use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Toast, ToastVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let variants = [
            ("Default", ToastVariant::Default, "Event created"),
            ("Success", ToastVariant::Success, "Changes saved"),
            ("Info", ToastVariant::Info, "A new version is available"),
            ("Warning", ToastVariant::Warning, "Your disk is almost full"),
            (
                "Destructive",
                ToastVariant::Destructive,
                "Could not send the file",
            ),
        ];
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(variants.map(|(name, variant, title)| {
                Button::new(name, name)
                    .variant(ButtonVariant::Outline)
                    .on_click(move |_, window, cx| {
                        Toast::new(title).variant(variant).show(window, cx);
                    })
            }))
    }
}
