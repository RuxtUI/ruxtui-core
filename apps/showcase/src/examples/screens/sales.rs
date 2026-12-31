use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, Avatar, Badge, BadgeVariant, Button, ButtonVariant, Card, CardContent,
    CardDescription, CardHeader, CardTitle, Chart, ChartKind, ChartSeries, DataTable,
    DataTableColumn, EmptyState, IconName, Input, InputChange, InputGroup, PieChart, ScrollArea,
    Sidebar, SidebarGroup, SidebarItem, SidebarTrigger, SortDirection, TableCell, Toast,
    ToastVariant, Toggle, ToggleGroup, ToggleVariant,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Under this width, the names of the pages leave the screen.
const NARROW: f32 = 1100.;

const PAGES: [(&str, IconName); 5] = [
    ("Overview", IconName::LayoutDashboard),
    ("Orders", IconName::ShoppingCart),
    ("Products", IconName::Package),
    ("Customers", IconName::Users),
    ("Reports", IconName::ChartColumn),
];

struct Period {
    name: &'static str,
    labels: &'static [&'static str],
    sales: &'static [f64],
    before: &'static [f64],
    orders: u32,
    customers: u32,
    /// Change of the orders, the average order and the customers, in percent.
    changes: [f64; 3],
}

const PERIODS: [Period; 3] = [
    Period {
        name: "Week",
        labels: &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        sales: &[1840., 2120., 1960., 2480., 3150., 3890., 2760.],
        before: &[1720., 1810., 2050., 2110., 2730., 3340., 2690.],
        orders: 214,
        customers: 38,
        changes: [6.1, 4.3, -2.6],
    },
    Period {
        name: "Month",
        labels: &["1", "4", "7", "10", "13", "16", "19", "22", "25", "28"],
        sales: &[
            6200., 7100., 6800., 8300., 9100., 8700., 9900., 11200., 10600., 12400.,
        ],
        before: &[
            5900., 6100., 6600., 7000., 7900., 8100., 8000., 9200., 9700., 9900.,
        ],
        orders: 1086,
        customers: 172,
        changes: [9.8, 5.0, 12.4],
    },
    Period {
        name: "Year",
        labels: &[
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        sales: &[
            42000., 45500., 51200., 49800., 56400., 61000., 58900., 63700., 68200., 72500., 88400.,
            96100.,
        ],
        before: &[
            38000., 39900., 43100., 45000., 47200., 50800., 52000., 53900., 57700., 61200., 74600.,
            80300.,
        ],
        orders: 8412,
        customers: 1940,
        changes: [14.2, 6.6, 21.0],
    },
];

const CHANNELS: [(&str, f64); 4] = [
    ("Store", 46.),
    ("Website", 31.),
    ("Partners", 15.),
    ("Phone", 8.),
];

struct Order {
    number: u32,
    customer: &'static str,
    product: &'static str,
    status: &'static str,
    total: f64,
}

const fn order(
    number: u32,
    customer: &'static str,
    product: &'static str,
    status: &'static str,
    total: f64,
) -> Order {
    Order {
        number,
        customer,
        product,
        status,
        total,
    }
}

const ORDERS: [Order; 8] = [
    order(2048, "Ana Souza", "Standing desk", "Paid", 549.),
    order(2047, "Leo Martins", "Wireless keyboard", "Sent", 89.9),
    order(2046, "Mia Chen", "Desk lamp", "Pending", 64.5),
    order(2045, "Noah Patel", "Office chair", "Paid", 329.),
    order(2044, "Eva Rossi", "Monitor arm", "Refunded", 118.),
    order(2043, "Omar Haddad", "Notebook, 3 pack", "Sent", 24.),
    order(2042, "Ines Costa", "Headphones", "Paid", 199.),
    order(2041, "Tom Baker", "Webcam", "Pending", 74.5),
];

const COLUMNS: [&str; 5] = ["Order", "Customer", "Product", "Status", "Total"];

/// Writes 12400 as `12,400`.
fn thousands(value: f64) -> String {
    let digits = format!("{value:.0}");
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

fn money(value: f64) -> String {
    format!("${}", thousands(value))
}

/// A dashboard: numbers of a period, a chart, the origin of the sales and the last orders.
pub struct Sales {
    page: usize,
    period: usize,
    search: Entity<Input>,
    query: String,
    sort: (usize, SortDirection),
    /// What the user chose, instead of what the width of the window asks for.
    collapsed: Option<bool>,
}

impl Sales {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Input::new("Search orders", cx).placeholder("Search orders"));
        cx.subscribe(&search, |this, _, event, cx| {
            if let InputChange::Change(value) = event {
                this.query = value.to_lowercase();
                cx.notify();
            }
        })
        .detach();
        Self {
            page: 0,
            period: 1,
            search,
            query: String::new(),
            sort: (0, SortDirection::Descending),
            collapsed: None,
        }
    }

    /// Positions of the orders that match the search, in the order of the table.
    fn found(&self) -> Vec<usize> {
        let mut found: Vec<_> = (0..ORDERS.len())
            .filter(|index| {
                let order = &ORDERS[*index];
                [order.customer, order.product, order.status]
                    .iter()
                    .any(|text| text.to_lowercase().contains(&self.query))
            })
            .collect();
        let (column, direction) = self.sort;
        found.sort_by(|a, b| {
            let (a, b) = (&ORDERS[*a], &ORDERS[*b]);
            let order = match column {
                0 => a.number.cmp(&b.number),
                1 => a.customer.cmp(b.customer),
                2 => a.product.cmp(b.product),
                3 => a.status.cmp(b.status),
                _ => a.total.total_cmp(&b.total),
            };
            match direction {
                SortDirection::Ascending => order,
                SortDirection::Descending => order.reverse(),
            }
        });
        found
    }

    fn navigation(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let items = PAGES.into_iter().enumerate().map(|(index, (name, icon))| {
            SidebarItem::new(name, name)
                .icon(icon)
                .active(self.page == index)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = index;
                    cx.notify();
                }))
        });
        let person = div()
            .flex()
            .items_center()
            .gap(space::SM)
            .child(Avatar::new("person", "Clara Dias"))
            .when(!collapsed, |this| {
                this.child(
                    div()
                        .child(div().font_weight(weight::MEDIUM).child("Clara Dias"))
                        .child(
                            div()
                                .text_token(text::SM)
                                .text_color(cx.theme().colors.muted_foreground)
                                .child("North store"),
                        ),
                )
            });
        Sidebar::new("pages", "Pages")
            .collapsed(collapsed)
            .groups([SidebarGroup::new("Store").items(items)])
            .footer(person)
    }

    fn header(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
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
            .flex_none()
            .items_center()
            .gap(space::MD)
            .h(px(60.))
            .px(space::LG)
            .border_b_1()
            .border_color(cx.theme().colors.border)
            .child(
                SidebarTrigger::new("toggle", "Pages")
                    .collapsed(collapsed)
                    .on_change(cx.listener(|this, collapsed: &bool, _, cx| {
                        this.collapsed = Some(*collapsed);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .text_token(text::LG)
                    .font_weight(weight::SEMIBOLD)
                    .child(PAGES[self.page].0),
            )
            .child(
                ToggleGroup::new("period", "Period")
                    .variant(ToggleVariant::Outline)
                    .size(ControlSize::Sm)
                    .items(periods),
            )
            .child(
                Button::new("export", "Export")
                    .icon(IconName::Download)
                    .size(ControlSize::Sm)
                    .on_click(|_, window, cx| {
                        Toast::new("The report is ready")
                            .variant(ToastVariant::Success)
                            .show(window, cx);
                    }),
            )
    }

    fn numbers(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let period = &PERIODS[self.period];
        let sum = |values: &[f64]| values.iter().sum::<f64>();
        let sales = sum(period.sales);
        let growth = (sales / sum(period.before) - 1.) * 100.;
        let [orders, average, customers] = period.changes;
        let muted = cx.theme().colors.muted_foreground;
        let number = |title: &'static str, icon, value: String, change: f64| {
            let (variant, arrow) = if change < 0. {
                (BadgeVariant::Destructive, IconName::TrendingDown)
            } else {
                (BadgeVariant::Success, IconName::TrendingUp)
            };
            Card::new().flex_1().min_w(px(170.)).child(
                CardContent::new().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::SM)
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_color(muted)
                                .child(title)
                                .child(ruxtui::Icon::new(icon)),
                        )
                        .child(
                            div()
                                .text_token(text::DISPLAY)
                                .font_weight(weight::SEMIBOLD)
                                .child(value),
                        )
                        .child(
                            div().flex().child(
                                Badge::new(format!("{change:+.1}%"))
                                    .variant(variant)
                                    .icon(arrow),
                            ),
                        ),
                ),
            )
        };
        let per_order = sales / f64::from(period.orders);
        div()
            .flex()
            .flex_wrap()
            .gap(space::LG)
            .child(number("Sales", IconName::DollarSign, money(sales), growth))
            .child(number(
                "Orders",
                IconName::ShoppingCart,
                thousands(period.orders.into()),
                orders,
            ))
            .child(number(
                "Average order",
                IconName::Receipt,
                money(per_order),
                average,
            ))
            .child(number(
                "New customers",
                IconName::UserPlus,
                thousands(period.customers.into()),
                customers,
            ))
    }

    fn charts(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let period = &PERIODS[self.period];
        let faint = cx.theme().colors.muted_foreground.opacity(0.5);
        let sales = Chart::new(
            "sales",
            "Sales of the period",
            period.labels.iter().copied(),
        )
        .kind(ChartKind::Area)
        .series(ChartSeries::new(
            "This period",
            period.sales.iter().copied(),
        ))
        .series(ChartSeries::new("Before", period.before.iter().copied()).color(faint))
        .format(money)
        .h(px(250.));
        let channels = CHANNELS
            .into_iter()
            .fold(
                PieChart::new("channels", "Sales by channel"),
                |pie, (name, part)| pie.slice(name, part),
            )
            .ring(true)
            .format(|part| format!("{part}%"))
            .h(px(250.));
        div()
            .flex()
            .flex_wrap()
            .gap(space::LG)
            .child(
                Card::new()
                    .flex_1()
                    .flex_basis(px(420.))
                    .min_w_0()
                    .child(
                        CardHeader::new()
                            .child(CardTitle::new("Sales"))
                            .child(CardDescription::new("Next to the period before")),
                    )
                    .child(CardContent::new().child(sales)),
            )
            .child(
                Card::new()
                    .flex_1()
                    .flex_basis(px(250.))
                    .min_w_0()
                    .child(
                        CardHeader::new()
                            .child(CardTitle::new("Channels"))
                            .child(CardDescription::new("Where the sales come from")),
                    )
                    .child(CardContent::new().child(channels)),
            )
    }

    fn orders(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let found = self.found();
        let rows = found.clone();
        let table = DataTable::new("orders", "Last orders", rows.len(), {
            move |row, column, _, _| {
                let order = &ORDERS[rows[row]];
                match column {
                    0 => format!("#{}", order.number).into(),
                    1 => order.customer.into(),
                    2 => order.product.into(),
                    3 => {
                        let variant = match order.status {
                            "Paid" => BadgeVariant::Success,
                            "Sent" => BadgeVariant::Info,
                            "Pending" => BadgeVariant::Warning,
                            _ => BadgeVariant::Secondary,
                        };
                        TableCell::element(Badge::new(order.status).variant(variant))
                            .label(order.status)
                    }
                    _ => format!("${:.2}", order.total).into(),
                }
            }
        });
        let table = COLUMNS
            .into_iter()
            .enumerate()
            .fold(table, |table, (index, name)| {
                let column = DataTableColumn::new(name).sortable();
                table.column(match index {
                    0 => column.width(px(100.)),
                    3 => column.width(px(120.)),
                    4 => column.width(px(110.)).align_end(),
                    _ => column.min_width(px(130.)),
                })
            })
            .sort(Some(self.sort))
            .on_sort(cx.listener(|this, sort, _, cx| {
                this.sort = *sort;
                cx.notify();
            }))
            .empty(EmptyState::new("No orders found").icon(IconName::Search))
            .h(px(340.));
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Last orders"))
                    .child(CardDescription::new(format!(
                        "{} of {}",
                        found.len(),
                        ORDERS.len()
                    )))
                    .action(
                        div()
                            .w(px(220.))
                            .child(InputGroup::new(self.search.clone()).leading(IconName::Search)),
                    ),
            )
            .child(CardContent::new().child(table))
    }

    fn content(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sections = div().flex().flex_col().gap(space::LG).p(space::LG);
        match self.page {
            0 => sections
                .child(self.numbers(cx))
                .child(self.charts(cx))
                .child(self.orders(cx)),
            1 => sections.child(self.orders(cx)),
            page => sections.child(
                EmptyState::new(format!("{} are not in this example", PAGES[page].0))
                    .description("The overview and the orders are.")
                    .icon(PAGES[page].1)
                    .child(
                        Button::new("back", "Open the overview")
                            .variant(ButtonVariant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page = 0;
                                cx.notify();
                            })),
                    ),
            ),
        }
    }
}

impl Render for Sales {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(NARROW);
        let collapsed = self.collapsed.unwrap_or(narrow);
        div()
            .flex()
            .size_full()
            .child(self.navigation(collapsed, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(collapsed, cx))
                    .child(
                        ScrollArea::new(("page", self.page), PAGES[self.page].0)
                            .flex_1()
                            .min_h_0()
                            .child(self.content(cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[test]
    fn writes_prices_with_commas() {
        assert_eq!(money(64.4), "$64");
        assert_eq!(money(753_800.), "$753,800");
        assert_eq!(money(1_200_000.), "$1,200,000");
    }

    #[gpui::test]
    fn orders_can_be_searched_and_sorted(cx: &mut TestAppContext) {
        let (sales, cx) = open(cx, Sales::new);
        sales.update(cx, |sales, _| {
            sales.query = "paid".into();
            assert_eq!(sales.found(), [0, 3, 6]);
            sales.sort = (4, SortDirection::Ascending);
            assert_eq!(sales.found(), [6, 3, 0]);
            for column in 1..4 {
                sales.sort = (column, SortDirection::Descending);
                assert_eq!(sales.found().len(), 3);
            }
        });
    }

    #[gpui::test]
    fn every_page_opens(cx: &mut TestAppContext) {
        let (sales, cx) = open(cx, Sales::new);
        for page in 0..PAGES.len() {
            sales.update(cx, |sales, cx| {
                sales.page = page;
                sales.collapsed = Some(page % 2 == 0);
                cx.notify();
            });
            cx.run_until_parked();
        }
    }
}
