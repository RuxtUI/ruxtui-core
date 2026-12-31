//! Layout of every variant and size, in both themes.

use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, rems,
};
use ruxtui::{
    ActiveTheme, Badge, BadgeVariant, Button, ButtonVariant, Card, CardContent, CardDescription,
    CardFooter, CardHeader, CardTitle, Checkbox, Icon, IconName, Theme, app_root,
    tokens::ControlSize,
};

struct Gallery<F>(F);

impl<F: Fn() -> AnyElement + 'static> Render for Gallery<F> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(cx).child(
            div()
                .flex()
                .child(div().debug_selector(|| "subject".into()).child((self.0)())),
        )
    }
}

fn open<E: IntoElement>(
    cx: &mut TestAppContext,
    build: impl Fn() -> E + 'static,
) -> &mut VisualTestContext {
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Gallery(move || build().into_any_element()));
    cx
}

fn measure(cx: &mut VisualTestContext) -> (f32, f32) {
    let size = cx.debug_bounds("subject").expect("painted").size;
    (size.width.into(), size.height.into())
}

#[gpui::test]
fn button_heights_match_the_scale(cx: &mut TestAppContext) {
    for (size, height) in [
        (ControlSize::Sm, 28.),
        (ControlSize::Md, 32.),
        (ControlSize::Lg, 36.),
    ] {
        let cx = open(cx, move || Button::new("save", "Save").size(size));
        assert_eq!(measure(cx).1, height);
    }
}

#[gpui::test]
fn icon_only_button_is_square(cx: &mut TestAppContext) {
    let cx = open(cx, || Button::icon_only("add", "Add", IconName::Plus));
    assert_eq!(measure(cx), (32., 32.));
}

#[gpui::test]
fn button_children_replace_the_label(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        Button::new("custom", "A label that is much longer")
            .child(div().w(px(20.)))
            .trailing_icon(IconName::ArrowRight)
    });
    let padding_and_border = 22.;
    let gap_and_icon = 22.;
    assert_eq!(measure(cx).0, 20. + padding_and_border + gap_and_icon);
}

#[gpui::test]
fn badge_and_icon_have_fixed_heights(cx: &mut TestAppContext) {
    let badge = open(cx, || Badge::new("main").icon(IconName::GitBranch));
    assert_eq!(measure(badge).1, 20.);
    let icon = open(cx, || Icon::new(IconName::Check).size(rems(0.75)));
    assert_eq!(measure(icon), (12., 12.));
}

#[gpui::test]
fn card_footer_reaches_the_bottom_edge(cx: &mut TestAppContext) {
    let content = || CardContent::new().child(div().h(px(10.)));
    let plain = measure(open(cx, move || Card::new().w(px(300.)).child(content()))).1;
    let with_footer = measure(open(cx, move || {
        Card::new()
            .w(px(300.))
            .child(content())
            .child(CardFooter::new().child(div().h(px(10.))))
    }))
    .1;
    let footer = 10. + 32. + 1.;
    assert_eq!(with_footer - plain, footer);
}

#[gpui::test]
fn every_variant_paints_in_both_themes(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        let buttons = [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Outline,
            ButtonVariant::Ghost,
            ButtonVariant::Destructive,
            ButtonVariant::Link,
        ];
        let badges = [
            BadgeVariant::Primary,
            BadgeVariant::Secondary,
            BadgeVariant::Outline,
            BadgeVariant::Info,
            BadgeVariant::Success,
            BadgeVariant::Warning,
            BadgeVariant::Destructive,
        ];
        Card::new()
            .child(
                CardHeader::new()
                    .child(CardTitle::new("Title"))
                    .child(CardDescription::new("Description"))
                    .action(Badge::new("New")),
            )
            .child(
                CardContent::new()
                    .children(badges.map(|variant| Badge::new("Badge").variant(variant)))
                    .children(buttons.map(|variant| {
                        Button::new(("on", variant as usize), "On").variant(variant)
                    }))
                    .children(buttons.map(|variant| {
                        Button::new(("off", variant as usize), "Off")
                            .variant(variant)
                            .disabled(true)
                    }))
                    .children([false, true].map(|checked| {
                        Checkbox::new(("checkbox", checked as usize), "Option").checked(checked)
                    })),
            )
    });
    for theme in [Theme::light(), Theme::dark()] {
        let background = theme.colors.background;
        cx.update(|_, cx| theme.apply(cx));
        // Walks the focus ring and the hover style through every control.
        for step in 0..12 {
            cx.simulate_keystrokes("tab");
            let position = gpui::point(px(30.), px(80. + step as f32 * 30.));
            cx.simulate_mouse_move(position, None, Default::default());
        }
        assert_eq!(cx.update(|_, cx| cx.theme().colors.background), background);
        assert!(measure(cx).1 > 400.);
    }
}
