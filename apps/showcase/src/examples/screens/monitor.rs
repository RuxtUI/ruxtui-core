use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    Badge, BadgeVariant, Card, CardContent, CardDescription, CardHeader, CardTitle, Progress,
    Table, TableCell, TableColumn,
};

const METERS: [(&str, &str, f32); 3] = [
    ("CPU", "8 cores", 34.),
    ("Memory", "9.9 of 16 GB", 62.),
    ("Disk", "405 of 512 GB", 79.),
];

const PROCESSES: [(&str, &str, &str, bool); 5] = [
    ("rust-analyzer", "18.2%", "2.1 GB", true),
    ("cargo", "9.6%", "840 MB", true),
    ("zed", "4.1%", "612 MB", true),
    ("postgres", "0.3%", "148 MB", true),
    ("backup", "0.0%", "12 MB", false),
];

/// Numbers at a glance, with the details in a table below.
pub struct Monitor;

fn meter((name, detail, percent): (&'static str, &'static str, f32)) -> Card {
    Card::new()
        .flex_1()
        .min_w(px(180.))
        .child(
            CardHeader::new()
                .child(CardTitle::new(name))
                .child(CardDescription::new(detail)),
        )
        .child(
            CardContent::new()
                .child(div().text_2xl().child(format!("{percent}%")))
                .child(Progress::new(name, name).value(percent)),
        )
}

fn status(running: bool) -> TableCell {
    let (label, variant) = if running {
        ("Running", BadgeVariant::Secondary)
    } else {
        ("Paused", BadgeVariant::Outline)
    };
    TableCell::element(Badge::new(label).variant(variant))
}

impl Render for Monitor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let processes = PROCESSES.iter().fold(
            Table::new("processes", "Processes")
                .column("Process")
                .column(TableColumn::new("Status").width(px(110.)))
                .column(TableColumn::new("CPU").width(px(90.)).align_end())
                .column(TableColumn::new("Memory").width(px(100.)).align_end()),
            |table, (name, cpu, memory, running)| {
                table.row([
                    (*name).into(),
                    status(*running),
                    (*cpu).into(),
                    (*memory).into(),
                ])
            },
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(div().flex().flex_wrap().gap_4().children(METERS.map(meter)))
            .child(processes)
    }
}
