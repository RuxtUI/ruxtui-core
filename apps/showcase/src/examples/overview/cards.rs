//! Cards of the overview that keep no state.

use gpui::{App, Div, ParentElement, Styled, div, px, relative};
use ruxtui::{
    ActiveTheme, Avatar, Badge, BadgeVariant, Button, ButtonGroup, ButtonVariant, Card,
    CardContent, CardDescription, CardHeader, CardTitle, IconName, Progress,
    tokens::{TextToken as _, space, text, weight},
};

const BUILDS: [(&str, f32); 7] = [
    ("Mon", 0.5),
    ("Tue", 0.79),
    ("Wed", 0.62),
    ("Thu", 1.),
    ("Fri", 0.87),
    ("Sat", 0.25),
    ("Sun", 0.17),
];

const DISK_SPACE: [(&str, &str, f32); 3] = [
    ("Build files", "18.4 GB", 74.),
    ("Crates", "3.1 GB", 28.),
    ("Toolchains", "2.2 GB", 20.),
];

const PEOPLE: [(&str, &str); 3] = [
    ("Ana Souza", "Owner"),
    ("Leo Martins", "Can edit"),
    ("Mia Chen", "Can view"),
];

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(space::SM)
}

pub fn builds(cx: &App) -> Card {
    let theme = cx.theme();
    let bars = BUILDS.map(|(day, amount)| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .justify_end()
            .items_center()
            .gap(space::XS)
            .child(
                div().flex().flex_1().w_full().items_end().child(
                    div()
                        .w_full()
                        .h(relative(amount))
                        .rounded(theme.radius_sm().min(px(6.)))
                        .bg(theme.colors.primary.opacity(0.45 + amount * 0.55)),
                ),
            )
            .child(
                div()
                    .text_token(text::XS)
                    .text_color(theme.colors.muted_foreground)
                    .child(day),
            )
    });
    Card::new()
        .child(
            CardHeader::new()
                .child(CardTitle::new("Builds this week"))
                .child(CardDescription::new("101 builds, 3 more than last week")),
        )
        .child(
            CardContent::new()
                .child(div().flex().gap(space::SM).h(px(160.)).children(bars))
                .child(Button::new("builds", "Open the report").w_full()),
        )
}

/// The looks of buttons and badges side by side.
pub fn controls() -> Card {
    Card::new()
        .child(CardHeader::new().child(CardTitle::new("Buttons and badges")))
        .child(
            CardContent::new()
                .child(
                    row()
                        .child(Button::new("primary", "Primary"))
                        .child(
                            Button::new("secondary", "Secondary").variant(ButtonVariant::Secondary),
                        )
                        .child(Button::new("outline", "Outline").variant(ButtonVariant::Outline))
                        .child(
                            Button::new("destructive", "Delete")
                                .variant(ButtonVariant::Destructive),
                        ),
                )
                .child(
                    row()
                        .child(Badge::new("Primary"))
                        .child(Badge::new("Secondary").variant(BadgeVariant::Secondary))
                        .child(Badge::new("Outline").variant(BadgeVariant::Outline))
                        .child(Badge::new("Failed").variant(BadgeVariant::Destructive)),
                )
                .child(
                    ButtonGroup::new("merge-options", "Merge").buttons([
                        Button::new("merge", "Merge").variant(ButtonVariant::Outline),
                        Button::icon_only(
                            "merge-more",
                            "More ways to merge",
                            IconName::ChevronDown,
                        )
                        .variant(ButtonVariant::Outline),
                    ]),
                ),
        )
}

pub fn disk_space() -> Card {
    let rows = DISK_SPACE.map(|(name, size, percent)| {
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(div().flex().justify_between().child(name).child(size))
            .child(Progress::new(name, name).value(percent))
    });
    Card::new()
        .child(
            CardHeader::new()
                .child(CardTitle::new("Disk space"))
                .child(CardDescription::new("What your projects take")),
        )
        .child(CardContent::new().children(rows))
}

pub fn people(cx: &App) -> Card {
    let muted = cx.theme().colors.muted_foreground;
    let rows = PEOPLE.map(|(name, access)| {
        div()
            .flex()
            .items_center()
            .gap(space::MD)
            .child(Avatar::new(name, name))
            .child(
                div()
                    .child(div().font_weight(weight::MEDIUM).child(name))
                    .child(div().text_token(text::XS).text_color(muted).child(access)),
            )
    });
    Card::new()
        .child(
            CardHeader::new()
                .child(CardTitle::new("Team"))
                .child(CardDescription::new("Three people can open this project")),
        )
        .child(CardContent::new().children(rows))
}
