use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Field, Input, Popover};

pub struct Example {
    open: bool,
    width: Entity<Input>,
    height: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            width: cx.new(|cx| Input::new("Width", cx).default_value("100%")),
            height: cx.new(|cx| Input::new("Height", cx).default_value("25px")),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = Button::new("open", "Dimensions").variant(ButtonVariant::Outline);
        let field = |id, label, input: &Entity<Input>| {
            Field::new(id, label)
                .target(input.focus_handle(cx))
                .child(input.clone())
        };

        div().child(
            Popover::new("dimensions", trigger)
                .open(self.open)
                .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                    this.open = *open;
                    cx.notify();
                }))
                .child(field("width", "Width", &self.width))
                .child(field("height", "Height", &self.height)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn edits_the_first_field_and_closes(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        activate(cx, 1);
        cx.run_until_parked();
        assert!(example.read_with(cx, |example, _| example.open));
        cx.simulate_input("!");
        cx.simulate_keystrokes("escape");
        example.read_with(cx, |example, cx| {
            assert!(!example.open);
            assert!(example.width.read(cx).value().contains('!'));
            assert_eq!(example.height.read(cx).value(), "25px");
        });
    }
}
