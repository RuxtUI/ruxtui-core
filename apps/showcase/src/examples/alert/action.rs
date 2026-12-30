use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Alert, Button, ButtonVariant, IconName, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(440.)).child(
            Alert::new("offline", "You are working offline")
                .description("Changes are saved on this computer until you reconnect.")
                .icon(IconName::WifiOff)
                .child(
                    Button::new("reconnect", "Reconnect")
                        .variant(ButtonVariant::Outline)
                        .size(ControlSize::Sm),
                ),
        )
    }
}
