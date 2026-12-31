use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, DataTable, DataTableColumn, DataTableEdit, tokens::space};

struct Product {
    name: String,
    stock: u32,
    price: f64,
}

pub struct Example {
    products: Vec<Product>,
    problem: Option<String>,
}

impl Default for Example {
    fn default() -> Self {
        let products = [
            ("Keyboard", 24, 89.9),
            ("Mouse", 61, 39.),
            ("Monitor", 8, 420.),
            ("Webcam", 0, 74.5),
        ];
        Self {
            products: products
                .map(|(name, stock, price)| Product {
                    name: name.into(),
                    stock,
                    price,
                })
                .into(),
            problem: None,
        }
    }
}

impl Example {
    fn edit(&mut self, edit: &DataTableEdit, cx: &mut Context<Self>) {
        let product = &mut self.products[edit.row];
        let text = edit.value.trim();
        let accepted = match edit.column {
            0 if !text.is_empty() => {
                product.name = text.into();
                true
            }
            1 => text.parse().map(|stock| product.stock = stock).is_ok(),
            2 => match text.parse::<f64>() {
                Ok(price) if price.is_finite() && price >= 0. => {
                    product.price = price;
                    true
                }
                _ => false,
            },
            _ => false,
        };
        self.problem = (!accepted).then(|| format!("\"{text}\" does not work here."));
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (cells, texts) = (cx.entity(), cx.entity());
        let total: f64 = self
            .products
            .iter()
            .map(|product| f64::from(product.stock) * product.price)
            .sum();
        let status = match &self.problem {
            Some(problem) => problem.clone(),
            None => format!("Total in stock: ${total:.2}"),
        };
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .w_full()
            .max_w(px(480.))
            .child(
                DataTable::new(
                    "stock",
                    "Stock",
                    self.products.len(),
                    move |row, column, _, cx| {
                        let product = &cells.read(cx).products[row];
                        match column {
                            0 => product.name.clone(),
                            1 => product.stock.to_string(),
                            _ => format!("${:.2}", product.price),
                        }
                    },
                )
                .column(DataTableColumn::new("Product").editable())
                .column(
                    DataTableColumn::new("Stock")
                        .width(px(100.))
                        .align_end()
                        .editable(),
                )
                .column(
                    DataTableColumn::new("Price")
                        .width(px(120.))
                        .align_end()
                        .editable(),
                )
                .edit_text(move |row, column, _, cx| {
                    let product = &texts.read(cx).products[row];
                    match column {
                        0 => product.name.clone(),
                        1 => product.stock.to_string(),
                        _ => product.price.to_string(),
                    }
                })
                .on_edit(cx.listener(|this, edit, _, cx| this.edit(edit, cx))),
            )
            .child(
                div()
                    .text_color(if self.problem.is_some() {
                        cx.theme().colors.destructive
                    } else {
                        cx.theme().colors.muted_foreground
                    })
                    .child(status),
            )
    }
}
