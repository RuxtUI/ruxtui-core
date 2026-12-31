//! Text editing: words, mouse selection, scrolling and input methods.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AppContext as _, Bounds, Entity, EntityInputHandler as _, Focusable as _, Modifiers,
    MouseButton, MouseDownEvent, OperatingSystem, Pixels, PlatformInfo, PlatformTarget,
    TestAppContext, VisualTestContext, point, px, size,
};
use ruxtui::{Input, InputChange};

const WORD_MODIFIER: &str = if cfg!(target_os = "macos") {
    "alt"
} else {
    "ctrl"
};

fn open<'a>(
    cx: &'a mut TestAppContext,
    text: &'static str,
) -> (Entity<Input>, &'a mut VisualTestContext) {
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let (input, cx) = cx.add_window_view(|_, cx| Input::new("Name", cx).default_value(text));
    cx.update(|window, cx| window.focus(&input.focus_handle(cx), cx));
    cx.run_until_parked();
    (input, cx)
}

fn value(input: &Entity<Input>, cx: &mut VisualTestContext) -> String {
    input.read_with(cx, |input, _| input.value().to_string())
}

fn selection(input: &Entity<Input>, cx: &mut VisualTestContext) -> std::ops::Range<usize> {
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.selected_text_range(false, window, cx).unwrap().range
        })
    })
}

fn word_keys(cx: &mut VisualTestContext, keys: &[&str]) {
    for key in keys {
        cx.simulate_keystrokes(&format!("{WORD_MODIFIER}-{key}"));
    }
}

fn element_bounds() -> Bounds<Pixels> {
    Bounds::new(point(px(0.), px(0.)), size(px(200.), px(20.)))
}

#[gpui::test]
fn moves_and_deletes_by_word(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "one two three");
    word_keys(cx, &["left", "left", "right"]);
    assert_eq!(selection(&input, cx), 7..7);
    word_keys(cx, &["backspace"]);
    assert_eq!(value(&input, cx), "one  three");
    word_keys(cx, &["delete"]);
    assert_eq!(value(&input, cx), "one ");
}

#[gpui::test]
fn takes_the_keys_of_a_mac_in_the_browser(cx: &mut TestAppContext) {
    cx.set_platform_info(PlatformInfo {
        os: OperatingSystem::Mac,
        target: PlatformTarget::Web,
    });
    let (input, cx) = open(cx, "one two");
    cx.simulate_keystrokes("alt-left");
    assert_eq!(selection(&input, cx), 4..4);
    cx.simulate_keystrokes("cmd-a");
    assert_eq!(selection(&input, cx), 0..7);
}

#[gpui::test]
fn extends_the_selection_with_shift(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "one two");
    word_keys(cx, &["shift-left"]);
    assert_eq!(selection(&input, cx), 4..7);
    cx.simulate_keystrokes("shift-right");
    assert_eq!(selection(&input, cx), 5..7);
    cx.simulate_keystrokes("shift-left shift-left");
    assert_eq!(selection(&input, cx), 3..7);
    cx.simulate_keystrokes("left");
    assert_eq!(selection(&input, cx), 3..3);
    word_keys(cx, &["shift-right"]);
    assert_eq!(selection(&input, cx), 3..7);
    cx.simulate_keystrokes("right home shift-end");
    assert_eq!(selection(&input, cx), 0..7);
}

#[gpui::test]
fn deleting_at_the_edges_does_nothing(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "a");
    cx.simulate_keystrokes("delete right home backspace left");
    assert_eq!(value(&input, cx), "a");
    assert_eq!(selection(&input, cx), 0..0);
}

#[gpui::test]
fn copying_without_a_selection_keeps_the_clipboard(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "text");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("before".into()));
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.simulate_keystrokes(&format!("{modifier}-c {modifier}-x"));
    let clipboard = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(clipboard.as_deref(), Some("before"));
    assert_eq!(value(&input, cx), "text");
}

#[gpui::test]
fn moving_after_a_release_that_was_missed_does_not_select(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "tap");
    let none = Modifiers::default();
    cx.simulate_mouse_down(point(px(1.), px(10.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(900.), px(10.)), None, none);
    assert!(selection(&input, cx).is_empty());
}

#[gpui::test]
fn dragging_selects_even_outside_the_field(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "drag across");
    let none = Modifiers::default();
    cx.simulate_mouse_down(point(px(1.), px(10.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(900.), px(300.)), MouseButton::Left, none);
    cx.simulate_mouse_up(point(px(900.), px(300.)), MouseButton::Left, none);
    assert_eq!(selection(&input, cx), 0..11);

    cx.simulate_mouse_move(point(px(1.), px(10.)), None, none);
    assert_eq!(selection(&input, cx), 0..11);
}

#[gpui::test]
fn click_count_selects_word_then_everything(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "one two");
    let mut click = |click_count, shift| {
        cx.simulate_event(MouseDownEvent {
            position: point(px(12.), px(10.)),
            modifiers: Modifiers {
                shift,
                ..Default::default()
            },
            button: MouseButton::Left,
            click_count,
            first_mouse: false,
        });
        selection(&input, cx)
    };
    assert_eq!(click(2, false), 0..3);
    assert_eq!(click(3, false), 0..7);
    let caret = click(1, false);
    assert!(caret.is_empty());
    assert_eq!(click(1, true), caret);
}

#[gpui::test]
fn long_text_scrolls_to_keep_the_caret_visible(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "");
    cx.simulate_resize(size(px(120.), px(60.)));
    cx.simulate_input(&"wide ".repeat(40));
    let mut caret_x = |keys: &str| {
        cx.simulate_keystrokes(keys);
        let caret = selection(&input, cx);
        cx.update(|window, cx| {
            input.update(cx, |input, cx| {
                input
                    .bounds_for_range(caret, element_bounds(), window, cx)
                    .unwrap()
                    .left()
            })
        })
    };
    for keys in ["end", "home"] {
        let x = caret_x(keys);
        assert!(x >= px(0.) && x <= px(120.), "{keys}: {x:?}");
    }
}

#[gpui::test]
fn input_method_composes_and_commits(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "é");
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "ni", Some(1..1), window, cx);
            assert_eq!(input.value(), "éni");
            assert_eq!(input.marked_text_range(window, cx), Some(1..3));
            assert_eq!(
                input.selected_text_range(false, window, cx).unwrap().range,
                2..2
            );
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_text_in_range(None, "你", window, cx);
            assert_eq!(input.value(), "é你");
            assert_eq!(input.marked_text_range(window, cx), None);

            input.replace_and_mark_text_in_range(None, "x", None, window, cx);
            input.unmark_text(window, cx);
            assert_eq!(input.marked_text_range(window, cx), None);
            assert_eq!(input.value(), "é你x");
        });
    });
}

#[gpui::test]
fn input_method_offsets_are_utf16(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "a👍b");
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            assert_eq!(input.text_length_utf16(window, cx), Some(4));
            let mut adjusted = None;
            let text = input.text_for_range(1..3, &mut adjusted, window, cx);
            assert_eq!(text.as_deref(), Some("👍"));
            assert_eq!(adjusted, Some(1..3));

            input.set_selected_text_range(1..3, window, cx);
            input.replace_text_in_range(None, "-", window, cx);
            assert_eq!(input.value(), "a-b");
            let start = input.character_index_for_point(point(px(0.), px(0.)), window, cx);
            assert_eq!(start, Some(0));
        });
    });
}

#[gpui::test]
fn renders_every_state(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "text");
    for (invalid, disabled) in [(true, false), (false, true), (true, true), (false, false)] {
        input.update(cx, |input, cx| {
            input.set_invalid(invalid, cx);
            input.set_disabled(disabled, cx);
        });
        cx.run_until_parked();
    }
    let built = cx.new(|cx| {
        Input::new("Other", cx)
            .placeholder("placeholder")
            .size(ruxtui::tokens::ControlSize::Lg)
            .invalid(true)
            .disabled(true)
    });
    assert_eq!(value(&built, cx), "");
}

fn undo(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
}

fn redo(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-z"
    } else {
        "ctrl-shift-z"
    });
}

#[gpui::test]
fn undoes_and_redoes_typing_by_word(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "");
    cx.simulate_input("one two");
    undo(cx);
    assert_eq!(value(&input, cx), "one ");
    undo(cx);
    undo(cx);
    assert_eq!(value(&input, cx), "");
    redo(cx);
    assert_eq!(value(&input, cx), "one ");
    assert_eq!(selection(&input, cx), 4..4);
    if cfg!(target_os = "macos") {
        redo(cx);
    } else {
        cx.simulate_keystrokes("ctrl-y");
    }
    redo(cx);
    assert_eq!(value(&input, cx), "one two");
}

#[gpui::test]
fn moving_the_caret_starts_another_undo_step(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "");
    cx.simulate_input("ab");
    cx.simulate_keystrokes("left right");
    cx.simulate_input("c");
    undo(cx);
    assert_eq!(value(&input, cx), "ab");
}

#[gpui::test]
fn undo_brings_back_deleted_text_and_the_selection(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "one two");
    cx.simulate_keystrokes("backspace backspace");
    undo(cx);
    assert_eq!(value(&input, cx), "one two");
    assert_eq!(selection(&input, cx), 7..7);

    word_keys(cx, &["shift-left"]);
    cx.simulate_input("x");
    assert_eq!(value(&input, cx), "one x");
    undo(cx);
    assert_eq!(value(&input, cx), "one two");
    assert_eq!(selection(&input, cx), 4..7);
}

#[gpui::test]
fn a_new_edit_drops_what_could_be_redone(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "");
    cx.simulate_input("a");
    undo(cx);
    cx.simulate_input("b");
    redo(cx);
    assert_eq!(value(&input, cx), "b");
}

#[gpui::test]
fn undo_takes_back_a_whole_composition(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "");
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "n", None, window, cx);
            input.replace_and_mark_text_in_range(None, "ni hao", None, window, cx);
            input.replace_text_in_range(None, "你好", window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(value(&input, cx), "你好");
    undo(cx);
    assert_eq!(value(&input, cx), "");
    redo(cx);
    assert_eq!(value(&input, cx), "你好");
}

#[gpui::test]
fn undo_reports_the_change_and_set_value_clears_it(cx: &mut TestAppContext) {
    let (input, cx) = open(cx, "");
    cx.simulate_input("a");
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    cx.update(|_, cx| {
        cx.subscribe(&input, move |_, event: &InputChange, _| {
            log.borrow_mut().push(event.clone());
        })
        .detach();
    });
    undo(cx);
    assert_eq!(*changes.borrow(), [InputChange::Change("".into())]);

    cx.simulate_input("a");
    input.update(cx, |input, cx| input.set_value("fixed", cx));
    undo(cx);
    assert_eq!(value(&input, cx), "fixed");
}
