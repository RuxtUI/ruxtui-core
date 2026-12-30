use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Button, Field, Input, RadioGroup, Select, Slider};

pub struct Example {
    name: Entity<Input>,
    region: Option<usize>,
    access: usize,
    seats: f32,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            name: cx.new(|cx| Input::new("Name", cx).placeholder("Acme")),
            region: None,
            access: 0,
            seats: 5.,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_5()
            .w_full()
            .max_w(px(360.))
            .child(
                Field::new("name", "Name")
                    .target(self.name.focus_handle(cx))
                    .child(self.name.clone()),
            )
            .child(
                Field::new("region", "Region")
                    .description("It cannot be changed later.")
                    .child(
                        Select::new("region", "Region")
                            .placeholder("Choose a region")
                            .options(["Europe", "South America", "United States"])
                            .selected(self.region)
                            .on_change(cx.listener(|this, index: &usize, _, cx| {
                                this.region = Some(*index);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Field::new("access", "Access").child(
                    RadioGroup::new("access", "Access")
                        .options(["Invited people", "Anyone with the link"])
                        .selected(Some(self.access))
                        .on_change(cx.listener(|this, index: &usize, _, cx| {
                            this.access = *index;
                            cx.notify();
                        })),
                ),
            )
            .child(
                Field::new("seats", format!("Seats: {}", self.seats)).child(
                    Slider::new("seats", "Seats")
                        .range(1., 20.)
                        .value(self.seats)
                        .on_change(cx.listener(|this, value: &f32, _, cx| {
                            this.seats = *value;
                            cx.notify();
                        })),
                ),
            )
            .child(Button::new("create", "Create workspace"))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn is_filled_with_the_keyboard(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("Acme");
        cx.simulate_keystrokes("tab down down enter tab down tab right");
        example.read_with(cx, |example, cx| {
            assert_eq!(example.name.read(cx).value(), "Acme");
            assert_eq!(example.region, Some(1));
            assert_eq!(example.access, 1);
            assert_eq!(example.seats, 6.);
        });
    }
}
