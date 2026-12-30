use gpui::{
    Context, Entity, Focusable, IntoElement, Render, Subscription, Window, div, prelude::*, px,
};
use ruxtui::{Field, NumberInput, NumberInputChange};

const PRICE: f64 = 12.;

pub struct Example {
    seats: Entity<NumberInput>,
    total: f64,
    _subscription: Subscription,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let seats = cx.new(|cx| {
            NumberInput::new("Seats", cx)
                .range(1., 50.)
                .default_value(5.)
        });
        let subscription = cx.subscribe(&seats, |this, _, event, cx| {
            if let NumberInputChange::Change(seats) = event {
                this.total = seats * PRICE;
                cx.notify();
            }
        });
        Self {
            seats,
            total: 5. * PRICE,
            _subscription: subscription,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(240.)).child(
            Field::new("seats", "Seats")
                .target(self.seats.focus_handle(cx))
                .description(format!("${} per month, up to 50 seats.", self.total))
                .child(self.seats.clone()),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_total_follows_the_seats(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab up");
        assert_eq!(example.read_with(cx, |example, _| example.total), 72.);
        cx.simulate_keystrokes("home shift-end");
        cx.simulate_input("80");
        cx.simulate_keystrokes("enter");
        assert_eq!(example.read_with(cx, |example, _| example.total), 600.);
    }
}
