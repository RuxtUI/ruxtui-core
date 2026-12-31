use gpui::{Context, Entity, Hsla, IntoElement, Render, Window, div, prelude::*, px, rgb};
use ruxtui::{
    ActiveTheme, ColorPicker, Input, NumberInput, PropertyGrid, PropertyGroup, PropertyRow, Select,
    Switch, tokens::ControlSize,
};

pub struct Example {
    name: Entity<Input>,
    width: Entity<NumberInput>,
    height: Entity<NumberInput>,
    fill: Hsla,
    align: usize,
    locked: bool,
    open: [bool; 3],
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut number = |label: &'static str, value: f64| {
            cx.new(|cx| {
                NumberInput::new(label, cx)
                    .size(ControlSize::Sm)
                    .range(1., 2000.)
                    .default_value(value)
            })
        };
        let (width, height) = (number("Width", 320.), number("Height", 180.));
        Self {
            name: cx.new(|cx| {
                Input::new("Name", cx)
                    .size(ControlSize::Sm)
                    .default_value("Cover")
            }),
            width,
            height,
            fill: rgb(0x257de0).into(),
            align: 0,
            locked: false,
            open: [true, true, false],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let align = Select::new("align", "Align")
            .size(ControlSize::Sm)
            .options(["Left", "Center", "Right"])
            .selected(Some(self.align))
            .on_change(cx.listener(|this, align, _, cx| {
                this.align = *align;
                cx.notify();
            }));
        let fill = ColorPicker::new("fill", "Fill")
            .size(ControlSize::Sm)
            .value(self.fill)
            .on_change(cx.listener(|this, color, _, cx| {
                this.fill = *color;
                cx.notify();
            }));
        let locked = Switch::new("locked", "Locked")
            .hide_label(true)
            .checked(self.locked)
            .on_change(cx.listener(|this, locked, _, cx| {
                this.locked = *locked;
                cx.notify();
            }));
        let colors = &cx.theme().colors;
        div()
            .w_full()
            .max_w(px(300.))
            .border_1()
            .border_color(colors.border)
            .bg(colors.card)
            .child(
                PropertyGrid::new("properties", "Properties of the shape")
                    .groups([
                        PropertyGroup::new("Shape").open(self.open[0]).rows([
                            PropertyRow::new("Name").child(self.name.clone()),
                            PropertyRow::new("Fill").child(fill),
                        ]),
                        PropertyGroup::new("Size").open(self.open[1]).rows([
                            PropertyRow::new("Width").child(self.width.clone()),
                            PropertyRow::new("Height").child(self.height.clone()),
                        ]),
                        PropertyGroup::new("Position").open(self.open[2]).rows([
                            PropertyRow::new("Align").child(align),
                            PropertyRow::new("Locked").child(locked),
                        ]),
                    ])
                    .on_toggle(cx.listener(|this, group: &usize, _, cx| {
                        this.open[*group] = !this.open[*group];
                        cx.notify();
                    })),
            )
    }
}
