use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Alert, AlertVariant, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .max_w(px(440.))
            .children([
                Alert::new("project", "This project is archived")
                    .description("You can read it but not change it.")
                    .icon(IconName::Archive),
                Alert::new("update", "A new version is available")
                    .description("It installs the next time you open the application.")
                    .icon(IconName::Info)
                    .variant(AlertVariant::Info),
                Alert::new("backup", "Backup complete")
                    .description("All the files are safe in the cloud.")
                    .icon(IconName::CircleCheck)
                    .variant(AlertVariant::Success),
                Alert::new("storage", "Storage almost full")
                    .description("Free some space to keep saving files.")
                    .icon(IconName::TriangleExclamationPoint)
                    .variant(AlertVariant::Warning),
                Alert::new("payment", "Payment failed")
                    .description("Check the card number and try again.")
                    .icon(IconName::CircleExclamationPoint)
                    .variant(AlertVariant::Destructive),
            ])
    }
}
