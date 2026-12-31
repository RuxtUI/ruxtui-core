use gpui::{
    Context, Div, FontWeight, Hsla, IntoElement, Render, Window, div, prelude::*, px, relative,
};
use ruxtui::{
    ActiveTheme, Avatar, Badge, BadgeVariant, Button, Card, CardContent, CardDescription,
    CardHeader, CardTitle, Chart, ChartKind, ChartSeries, EmptyState, Icon, IconName, PieChart,
    ScrollArea, Sidebar, SidebarGroup, SidebarItem, Status, StatusVariant, Table, TableCell,
    TableColumn, Toast, ToastVariant, Toggle, ToggleGroup, ToggleVariant, tokens::space,
};

/// What one range of time shows.
struct Period {
    name: &'static str,
    labels: [&'static str; 8],
    web: [f64; 8],
    mobile: [f64; 8],
    /// Value, change and whether the change is good, for each number in [`STATS`].
    stats: [(&'static str, &'static str, bool); 4],
}

const PERIODS: [Period; 3] = [
    Period {
        name: "Day",
        labels: ["00h", "03h", "06h", "09h", "12h", "15h", "18h", "21h"],
        web: [42., 28., 51., 118., 164., 152., 187., 131.],
        mobile: [31., 19., 38., 72., 96., 88., 124., 107.],
        stats: [
            ("1.24M", "+12.4%", true),
            ("184 ms", "-8.1%", true),
            ("0.04%", "-0.02%", true),
            ("61%", "+4.0%", false),
        ],
    },
    Period {
        name: "Week",
        labels: ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed", "Today"],
        web: [780., 812., 540., 498., 860., 904., 951., 873.],
        mobile: [420., 466., 512., 530., 488., 510., 547., 575.],
        stats: [
            ("8.61M", "+6.9%", true),
            ("191 ms", "-3.2%", true),
            ("0.06%", "+0.01%", false),
            ("58%", "-1.7%", true),
        ],
    },
    Period {
        name: "Month",
        labels: ["1", "5", "9", "13", "17", "21", "25", "29"],
        web: [2100., 2380., 2290., 2610., 2840., 2790., 3120., 3350.],
        mobile: [1200., 1310., 1480., 1520., 1760., 1890., 2010., 2240.],
        stats: [
            ("34.8M", "+21.0%", true),
            ("202 ms", "-11.5%", true),
            ("0.05%", "-0.03%", true),
            ("55%", "-2.3%", true),
        ],
    },
];

const STATS: [(&str, IconName); 4] = [
    ("Requests", IconName::Activity),
    ("Response time", IconName::Timer),
    ("Errors", IconName::CircleX),
    ("Memory", IconName::MemoryStick),
];

/// Heights of the small bars of each number, from 0 to 1.
const TRENDS: [[f32; 14]; 4] = [
    [
        0.3, 0.36, 0.3, 0.45, 0.5, 0.44, 0.58, 0.55, 0.66, 0.6, 0.74, 0.8, 0.88, 1.,
    ],
    [
        0.9, 1., 0.84, 0.8, 0.86, 0.7, 0.72, 0.62, 0.66, 0.55, 0.5, 0.52, 0.44, 0.4,
    ],
    [
        0.5, 0.42, 0.8, 0.46, 0.4, 0.36, 0.3, 0.6, 0.32, 0.26, 0.22, 0.28, 0.2, 0.18,
    ],
    [
        0.5, 0.54, 0.52, 0.6, 0.58, 0.64, 0.62, 0.7, 0.68, 0.74, 0.78, 0.76, 0.84, 0.88,
    ],
];

const SERVICES: [(&str, &str, &str, f32, &str); 3] = [
    ("api-gateway", "São Paulo", "Healthy", 0.42, "2 min ago"),
    ("checkout", "Virginia", "Healthy", 0.67, "1 hour ago"),
    ("image-resizer", "Frankfurt", "Slow", 0.91, "3 hours ago"),
];

/// The state of some servers: numbers, charts and a table, for a day, a week or a month.
pub struct Monitor {
    page: &'static str,
    period: usize,
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            page: "Overview",
            period: 0,
        }
    }
}

impl Monitor {
    fn item(&self, name: &'static str, icon: IconName, cx: &mut Context<Self>) -> SidebarItem {
        SidebarItem::new(name, name)
            .icon(icon)
            .active(self.page == name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = name;
                cx.notify();
            }))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar {
        let muted = cx.theme().colors.muted_foreground;
        let person = |name: &'static str, detail: &'static str, avatar: Avatar| {
            div()
                .flex()
                .items_center()
                .gap(space::SM)
                .p(space::XS)
                .child(avatar)
                .child(
                    div()
                        .min_w_0()
                        .line_height(px(18.))
                        .child(div().font_weight(FontWeight::MEDIUM).truncate().child(name))
                        .child(div().text_xs().text_color(muted).truncate().child(detail)),
                )
        };
        Sidebar::new("navigation", "Main")
            .header(person(
                "Northwind",
                "Production",
                Avatar::new("team", "Northwind"),
            ))
            .groups([
                SidebarGroup::new("Monitor").items([
                    self.item("Overview", IconName::LayoutDashboard, cx),
                    self.item("Services", IconName::Server, cx),
                    self.item("Alerts", IconName::Bell, cx)
                        .badge(Badge::new("2").variant(BadgeVariant::Warning)),
                    self.item("Logs", IconName::ScrollText, cx),
                ]),
                SidebarGroup::new("Release").items([
                    self.item("Deploys", IconName::Rocket, cx),
                    self.item("Databases", IconName::Database, cx),
                    self.item("Secrets", IconName::KeyRound, cx),
                ]),
            ])
            .footer(person(
                "Ana Souza",
                "ana@northwind.dev",
                Avatar::new("ana", "Ana Souza"),
            ))
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let periods = PERIODS.iter().enumerate().map(|(index, period)| {
            Toggle::new(period.name, period.name)
                .pressed(self.period == index)
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.period = index;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .items_center()
            .gap(space::MD)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.page),
                    )
                    .child(Status::new("All regions online").variant(StatusVariant::Success)),
            )
            .child(
                ToggleGroup::new("period", "Period")
                    .variant(ToggleVariant::Outline)
                    .items(periods),
            )
            .child(
                Button::new("deploy", "Deploy")
                    .icon(IconName::Rocket)
                    .on_click(|_, window, cx| {
                        Toast::new("The deploy started")
                            .description("It takes about 2 minutes.")
                            .variant(ToastVariant::Success)
                            .show(window, cx);
                    }),
            )
    }

    fn overview(&self, cx: &mut Context<Self>) -> Div {
        let period = &PERIODS[self.period];
        let (charts, muted) = (cx.theme().colors.charts, cx.theme().colors.muted_foreground);
        let stats = period
            .stats
            .into_iter()
            .enumerate()
            .map(|(index, value)| stat(index, value, charts[index], muted));
        let traffic = Card::new()
            .flex_1()
            .min_w(px(360.))
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Traffic"))
                    .child(CardDescription::new("Thousands of requests, by platform")),
            )
            .child(
                CardContent::new().child(
                    Chart::new("traffic", "Traffic by platform", period.labels)
                        .kind(ChartKind::Area)
                        .stacked(true)
                        .series(ChartSeries::new("Web", period.web))
                        .series(ChartSeries::new("Mobile", period.mobile)),
                ),
            );
        let regions = Card::new()
            .w(px(280.))
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Regions"))
                    .child(CardDescription::new("Where the requests come from")),
            )
            .child(
                CardContent::new().child(
                    PieChart::new("regions", "Requests by region")
                        .slice("South America", 48.)
                        .slice("North America", 27.)
                        .slice("Europe", 16.)
                        .slice("Asia", 9.)
                        .center(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .child(
                                    div()
                                        .text_2xl()
                                        .line_height(px(30.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("4"),
                                )
                                .child(div().text_xs().text_color(muted).child("regions")),
                        ),
                ),
            );
        let services = SERVICES.into_iter().fold(
            Table::new("services", "Services")
                .column("Service")
                .column("Region")
                .column("State")
                .column("Processor")
                .column(TableColumn::new("Last deploy").align_end()),
            |table, (name, region, state, processor, deploy)| {
                let variant = if state == "Healthy" {
                    BadgeVariant::Success
                } else {
                    BadgeVariant::Warning
                };
                table.row([
                    name.into(),
                    region.into(),
                    TableCell::element(Badge::new(state).variant(variant)),
                    load(processor, cx),
                    deploy.into(),
                ])
            },
        );

        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(div().flex().flex_wrap().gap(space::LG).children(stats))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::LG)
                    .child(traffic)
                    .child(regions),
            )
            .child(services)
    }
}

/// One number, how it changed and its trend.
fn stat(
    index: usize,
    (value, change, good): (&'static str, &'static str, bool),
    color: Hsla,
    muted: Hsla,
) -> Card {
    let (name, icon) = STATS[index];
    let bars = TRENDS[index].map(|height| {
        div()
            .flex_1()
            .h(relative(height))
            .rounded(px(2.))
            .bg(color.opacity(0.35 + height * 0.65))
    });
    let arrow = if change.starts_with('+') {
        IconName::TrendingUp
    } else {
        IconName::TrendingDown
    };
    let variant = if good {
        BadgeVariant::Success
    } else {
        BadgeVariant::Warning
    };
    Card::new().flex_1().min_w(px(150.)).child(
        CardContent::new()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .text_color(muted)
                    .child(Icon::new(icon))
                    .child(name),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(26.))
                            .line_height(px(32.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value),
                    )
                    .child(Badge::new(change).icon(arrow).variant(variant)),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(3.))
                    .h(px(32.))
                    .children(bars),
            ),
    )
}

/// How much of its limit a service uses, as a bar and a number.
fn load(value: f32, cx: &mut Context<Monitor>) -> TableCell {
    let colors = &cx.theme().colors;
    let color = if value > 0.85 {
        colors.warning
    } else {
        colors.charts[0]
    };
    let percent = format!("{:.0}%", value * 100.);
    TableCell::element(
        div()
            .flex()
            .items_center()
            .gap(space::SM)
            .child(
                div()
                    .w(px(96.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(colors.muted)
                    .child(div().h_full().w(relative(value)).rounded_full().bg(color)),
            )
            .child(percent.clone()),
    )
    .label(percent)
}

impl Render for Monitor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.page == "Overview" {
            self.overview(cx).into_any_element()
        } else {
            EmptyState::new(format!("{} go here", self.page))
                .description("This example only has the overview.")
                .into_any_element()
        };
        div().flex().size_full().child(self.sidebar(cx)).child(
            ScrollArea::new("page", self.page)
                .flex_1()
                .min_w_0()
                .h_full()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::LG)
                        .p(space::XL)
                        .child(self.header(cx))
                        .child(content),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn shows_every_page_and_period(cx: &mut TestAppContext) {
        let (monitor, cx) = open(cx, |_| Monitor::default());
        for page in ["Services", "Overview"] {
            for period in 0..PERIODS.len() {
                monitor.update(cx, |monitor, cx| {
                    (monitor.page, monitor.period) = (page, period);
                    cx.notify();
                });
                cx.run_until_parked();
            }
        }
    }
}
