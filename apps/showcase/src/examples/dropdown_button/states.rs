use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, DropdownButton, MenuEntry, MenuList, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let buttons = [
            Button::new("small", "Small")
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Sm),
            Button::new("secondary", "Secondary").variant(ButtonVariant::Secondary),
            Button::new("saving", "Saving").loading(true),
            Button::new("disabled", "Disabled")
                .variant(ButtonVariant::Outline)
                .disabled(true),
        ];
        div().flex().flex_wrap().items_center().gap_3().children(
            buttons.into_iter().enumerate().map(|(index, button)| {
                DropdownButton::new(index, button)
                    .menu(MenuList::new().items(["Save as", "Save a copy"].map(MenuEntry::new)))
            }),
        )
    }
}
