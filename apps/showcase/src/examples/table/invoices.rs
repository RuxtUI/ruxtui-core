use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Badge, BadgeVariant, Table, TableCell, TableColumn};

fn status(label: &'static str, variant: BadgeVariant) -> TableCell {
    TableCell::element(Badge::new(label).variant(variant))
}

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(480.)).child(
            Table::new("invoices", "Invoices")
                .column("Client")
                .column(TableColumn::new("Status").width(px(110.)))
                .column(TableColumn::new("Amount").width(px(100.)).align_end())
                .row([
                    "Acme".into(),
                    status("Paid", BadgeVariant::Secondary),
                    "$250.00".into(),
                ])
                .row([
                    "Globex".into(),
                    status("Pending", BadgeVariant::Outline),
                    "$120.00".into(),
                ])
                .row([
                    "Initech".into(),
                    status("Overdue", BadgeVariant::Destructive),
                    "$75.50".into(),
                ]),
        )
    }
}
