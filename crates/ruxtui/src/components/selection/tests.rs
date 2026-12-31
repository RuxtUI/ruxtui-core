use std::{cell::Cell, cell::RefCell, rc::Rc};

use gpui::{Modifiers, TestAppContext, VisualTestContext, red};

use super::*;
use crate::{
    Button, CodeBlock, Heading, Input, Markdown, Paragraph, ScrollArea, Table,
    components::testing::{draw, press},
};

const SHORTCUT: Modifiers = Modifiers {
    control: cfg!(not(target_os = "macos")),
    platform: cfg!(target_os = "macos"),
    alt: false,
    shift: false,
    function: false,
};

fn copied(cx: &mut VisualTestContext) -> Option<String> {
    cx.write_to_clipboard(ClipboardItem::new_string("nothing".into()));
    shortcut(cx, "c");
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .filter(|text| text != "nothing")
}

fn shortcut(cx: &mut VisualTestContext, key: &str) {
    let system = if SHORTCUT.control { "ctrl" } else { "cmd" };
    cx.simulate_keystrokes(&format!("{system}-{key}"));
}

/// Position in the element with this selector.
fn at(cx: &mut VisualTestContext, selector: &'static str, x: f32, y: f32) -> Point<Pixels> {
    cx.debug_bounds(selector).expect("painted").origin + point(px(x), px(y))
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    let none = Modifiers::default();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    cx.simulate_mouse_up(to, MouseButton::Left, none);
}

fn clicks(cx: &mut VisualTestContext, position: Point<Pixels>, count: usize, modifiers: Modifiers) {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers,
        button: MouseButton::Left,
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers,
        button: MouseButton::Left,
        click_count: count,
    });
}

fn article() -> impl IntoElement {
    div().debug_selector(|| "article".into()).child(
        SelectionArea::new("article", "Article")
            .w(px(400.))
            .child(Heading::new("title", "Release notes"))
            .child(Paragraph::new("Opens large files."))
            .child(
                div()
                    .debug_selector(|| "last".into())
                    .child(Paragraph::new("Copies text.")),
            ),
    )
}

#[gpui::test]
fn drags_from_one_text_to_another(cx: &mut TestAppContext) {
    let cx = draw(cx, article);
    let start = at(cx, "article", 0., 5.);
    let end = at(cx, "last", 390., 5.);
    drag(cx, start, end);
    let everything = "Release notes\nOpens large files.\nCopies text.";
    assert_eq!(copied(cx).as_deref(), Some(everything));

    // Backwards it selects the same.
    drag(cx, end, start);
    assert_eq!(copied(cx).as_deref(), Some(everything));

    // A click takes the selection away.
    cx.simulate_click(end, Modifiers::default());
    assert_eq!(copied(cx), None);
}

#[gpui::test]
fn follows_the_pointer_outside_the_area(cx: &mut TestAppContext) {
    let cx = draw(cx, article);
    let start = at(cx, "last", 0., 5.);
    drag(cx, start, start + point(px(600.), px(200.)));
    assert_eq!(copied(cx).as_deref(), Some("Copies text."));
}

#[gpui::test]
fn stops_when_the_button_was_released_outside_the_window(cx: &mut TestAppContext) {
    let cx = draw(cx, article);
    let (start, end) = (at(cx, "last", 0., 5.), at(cx, "last", 390., 5.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, None, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    assert_eq!(copied(cx), None);
}

#[gpui::test]
fn more_clicks_select_a_word_and_a_line(cx: &mut TestAppContext) {
    let cx = draw(cx, || {
        div()
            .debug_selector(|| "code".into())
            .child(SelectableText::new("code", "let total\nlet other"))
    });
    let position = at(cx, "code", 2., 25.);
    clicks(cx, position, 2, Modifiers::default());
    assert_eq!(copied(cx).as_deref(), Some("let"));
    clicks(cx, position, 3, Modifiers::default());
    assert_eq!(copied(cx).as_deref(), Some("let other"));
}

#[gpui::test]
fn shift_and_a_click_extend(cx: &mut TestAppContext) {
    let cx = draw(cx, article);
    let (start, end) = (at(cx, "article", 0., 5.), at(cx, "last", 390., 5.));
    cx.simulate_click(start, Modifiers::default());
    clicks(cx, end, 1, Modifiers::shift());
    assert!(copied(cx).unwrap().ends_with("Copies text."));
}

#[gpui::test]
fn the_keyboard_selects(cx: &mut TestAppContext) {
    let cx = draw(cx, article);
    press(cx, "tab shift-right shift-right shift-right shift-left");
    assert_eq!(copied(cx).as_deref(), Some("Re"));
    press(cx, "shift-end shift-right");
    assert_eq!(copied(cx).as_deref(), Some("Release notes\n"));
    press(cx, "shift-right");
    assert_eq!(copied(cx).as_deref(), Some("Release notes\nO"));
    press(cx, "shift-left shift-left");
    assert_eq!(copied(cx).as_deref(), Some("Release notes"));
    press(cx, "shift-down shift-down shift-end");
    assert!(copied(cx).unwrap().ends_with("Copies text."));
    press(cx, "shift-up shift-home");
    assert_eq!(copied(cx).as_deref(), Some("Release notes\n"));
    press(cx, "shift-up shift-up");
    assert_eq!(copied(cx), None);
    // There is nothing before the start.
    press(cx, "shift-left");
    assert_eq!(copied(cx), None);
    press(cx, "shift-down shift-down shift-down shift-right");
    assert!(copied(cx).unwrap().ends_with("Copies text."));
}

#[gpui::test]
fn shortcuts_select_words_and_everything(cx: &mut TestAppContext) {
    let cx = draw(cx, article);
    press(cx, "tab");
    shortcut(cx, "a");
    assert_eq!(copied(cx).unwrap().lines().count(), 3);
    cx.dispatch_action(SelectTextStart);
    assert_eq!(copied(cx), None);
    cx.dispatch_action(SelectWordRight);
    assert_eq!(copied(cx).as_deref(), Some("Release"));
    cx.dispatch_action(SelectWordLeft);
    assert_eq!(copied(cx), None);
    cx.dispatch_action(SelectTextEnd);
    assert!(copied(cx).unwrap().ends_with("Copies text."));
}

#[gpui::test]
fn wrapped_rows_have_their_own_ends(cx: &mut TestAppContext) {
    let text = "one two three four five six seven eight nine ten";
    let cx = draw(cx, move || {
        div()
            .w(px(100.))
            .text_center()
            .child(SelectableText::new("text", text))
    });
    press(cx, "tab shift-end");
    let row = copied(cx).unwrap();
    assert!(row.len() < text.len() && !row.ends_with(' '), "{row}");
    press(cx, "shift-end");
    assert_eq!(copied(cx).as_ref(), Some(&row));
    press(cx, "shift-down shift-down");
    assert!(copied(cx).unwrap().len() > row.len());
}

#[gpui::test]
fn cells_of_a_row_are_apart(cx: &mut TestAppContext) {
    let cx = draw(cx, || {
        SelectionArea::new("area", "Invoices").w(px(400.)).child(
            Table::new("table", "Invoices")
                .column("Client")
                .column("Amount")
                .row(["Acme", "$250"])
                .row(["Globex", "$120"]),
        )
    });
    press(cx, "tab");
    shortcut(cx, "a");
    assert_eq!(copied(cx).as_deref(), Some("Acme\t$250\nGlobex\t$120"));
}

#[gpui::test]
fn selects_code_and_keeps_empty_lines(cx: &mut TestAppContext) {
    let cx = draw(cx, || {
        div().debug_selector(|| "area".into()).child(
            SelectionArea::new("area", "Code")
                .w(px(300.))
                .child(CodeBlock::new("block", "one\n\ntwo")),
        )
    });
    let lines = cx.debug_bounds("ruxtui-code-block-lines").unwrap();
    drag(
        cx,
        lines.origin + point(px(12.), px(2.)),
        lines.bottom_right() - point(px(1.), px(14.)),
    );
    assert_eq!(copied(cx).as_deref(), Some("one\n\ntwo"));
}

#[gpui::test]
fn links_open_with_a_click_but_not_while_selecting(cx: &mut TestAppContext) {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let log = opened.clone();
    let cx = draw(cx, move || {
        let log = log.clone();
        div().debug_selector(|| "area".into()).child(
            SelectionArea::new("area", "Answer").w(px(400.)).child(
                Markdown::new("text", "[a long enough link](https://a.dev) and `more`")
                    .on_link(move |url, _, _| log.borrow_mut().push(url.to_string())),
            ),
        )
    });
    let link = at(cx, "area", 12., 10.);
    drag(cx, link, link + point(px(60.), px(0.)));
    assert!(opened.borrow().is_empty());
    assert!(copied(cx).is_some());

    let elsewhere = at(cx, "area", 390., 10.);
    cx.simulate_click(elsewhere, Modifiers::default());
    assert!(opened.borrow().is_empty());

    cx.simulate_mouse_move(link, None, Modifiers::default());
    cx.simulate_click(link, Modifiers::default());
    assert_eq!(*opened.borrow(), ["https://a.dev"]);

    cx.simulate_mouse_move(elsewhere, None, Modifiers::default());
    press(cx, "tab enter");
    assert_eq!(opened.borrow().len(), 2);
}

#[gpui::test]
fn controls_inside_keep_their_clicks_and_keys(cx: &mut TestAppContext) {
    let clicked = Rc::new(Cell::new(0));
    let count = clicked.clone();
    let field = Rc::new(RefCell::new(None));
    let slot = field.clone();
    let cx = draw(cx, move || {
        let count = count.clone();
        div().debug_selector(|| "area".into()).child(
            SelectionArea::new("area", "Form")
                .w(px(300.))
                .child(Paragraph::new("Some text"))
                .child(
                    div().debug_selector(|| "button".into()).child(
                        Button::new("button", "Save")
                            .on_click(move |_, _, _| count.set(count.get() + 1)),
                    ),
                )
                .children(slot.borrow().clone()),
        )
    });
    let input = cx.update(|_, cx| {
        cx.new(|cx| {
            let mut input = Input::new("Name", cx);
            input.set_value("typed", cx);
            input
        })
    });
    *field.borrow_mut() = Some(input);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    crate::components::testing::click(cx, "button");
    assert_eq!(clicked.get(), 1);
    press(cx, "tab");
    shortcut(cx, "a");
    assert_eq!(copied(cx).as_deref(), Some("typed"));
}

#[gpui::test]
fn a_click_beside_the_texts_starts_at_the_nearest(cx: &mut TestAppContext) {
    let cx = draw(cx, || {
        div().debug_selector(|| "area".into()).child(
            SelectionArea::new("area", "Text")
                .w(px(300.))
                .p(px(40.))
                .child(Paragraph::new("Some text")),
        )
    });
    let (start, end) = (at(cx, "area", 5., 5.), at(cx, "area", 295., 90.));
    drag(cx, start, end);
    assert_eq!(copied(cx).as_deref(), Some("Some text"));
}

#[gpui::test]
fn the_selection_survives_texts_that_go_away(cx: &mut TestAppContext) {
    let texts = Rc::new(RefCell::new(vec!["Olá mundo", "Second"]));
    let shown = texts.clone();
    let cx = draw(cx, move || {
        SelectionArea::new("area", "Text")
            .w(px(300.))
            .children(shown.borrow().iter().map(|text| Paragraph::new(*text)))
    });
    press(cx, "tab");
    shortcut(cx, "a");
    for (left, expected) in [(vec!["é"], Some("é")), (vec![], None)] {
        *texts.borrow_mut() = left;
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(copied(cx).as_deref(), expected);
        press(cx, "shift-down shift-up shift-end");
        shortcut(cx, "a");
    }
}

#[gpui::test]
fn scrolls_to_what_the_keyboard_selects(cx: &mut TestAppContext) {
    let cx = draw(cx, || {
        ScrollArea::new("scroll", "Text").size(px(100.)).child(
            SelectionArea::new("area", "Text").children((0..20).map(|index| {
                div()
                    .debug_selector(move || format!("line-{index}"))
                    .child(Paragraph::new("Line"))
            })),
        )
    });
    let before = cx.debug_bounds("line-19").unwrap().top();
    press(cx, "tab tab");
    cx.dispatch_action(SelectTextEnd);
    cx.run_until_parked();
    assert!(cx.debug_bounds("line-19").unwrap().top() < before);
}

#[gpui::test]
fn highlights_that_do_not_fit_are_left_out(cx: &mut TestAppContext) {
    let style = HighlightStyle::color(red());
    let cx = draw(cx, move || {
        SelectableText::new("text", "é = 1").highlights([(0..2, style), (3..90, style)])
    });
    press(cx, "tab");
    shortcut(cx, "a");
    assert_eq!(copied(cx).as_deref(), Some("é = 1"));
}

#[gpui::test]
fn code_that_does_not_fit_scrolls_while_selecting(cx: &mut TestAppContext) {
    let cx = draw(cx, || {
        SelectionArea::new("area", "Code")
            .w(px(300.))
            .child(Paragraph::new("Before"))
            .child(CodeBlock::new("block", "word ".repeat(100)))
    });
    let lines = cx.debug_bounds("ruxtui-code-block-lines").unwrap();
    let start = lines.origin + point(px(20.), px(5.));
    drag(cx, start, start + point(px(600.), px(0.)));
    cx.run_until_parked();
    let after = cx.debug_bounds("ruxtui-code-block-lines").unwrap();
    assert!(after.left() < lines.left());
}
