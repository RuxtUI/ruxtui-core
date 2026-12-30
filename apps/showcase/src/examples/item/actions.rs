use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Avatar, Button, ButtonVariant, Item, ItemVariant, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(400.)).child(
            Item::new("member", "Ana Souza")
                .description("Invited yesterday")
                .media(Avatar::new("photo", "Ana Souza"))
                .variant(ItemVariant::Outline)
                .child(
                    Button::new("resend", "Send again")
                        .variant(ButtonVariant::Outline)
                        .size(ControlSize::Sm),
                ),
        )
    }
}
