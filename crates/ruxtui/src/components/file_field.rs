use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use gpui::{
    App, ElementId, IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role, SharedString,
    Styled, Window, div, prelude::*, rems,
};

use super::{
    IconName, focus,
    paths::{Accepts, PathsHandler},
    picker_field::{self, PickerField},
};
use crate::{ActiveTheme, tokens::ControlSize};

/// Field that keeps the path of a file or of a folder.
///
/// A click, Enter or Space open the dialog of the system, and a file dropped on the field
/// is taken too. Backspace and Delete clear it. A path that does not fit loses its start,
/// so the name stays visible.
///
/// It is controlled: the caller keeps the paths, passes them to [`value`](Self::value) and
/// updates them in [`on_change`](Self::on_change). The dialog shows every kind of file, so
/// check the paths there. It fills the width of its container.
///
/// ```
/// # use ruxtui::FileField;
/// FileField::new("export", "Export folder")
///     .folder(true)
///     .placeholder("Choose a folder")
///     .on_change(|paths, _window, _cx| println!("{paths:?}"));
/// ```
#[derive(IntoElement)]
pub struct FileField {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    value: Vec<PathBuf>,
    accepts: Accepts,
    icon: Option<IconName>,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
    on_change: Option<PathsHandler>,
}

impl FileField {
    /// Creates an empty field for one file. Screen readers announce `label`. The `id` must
    /// be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: "Choose a file".into(),
            value: Vec::new(),
            accepts: Accepts::default(),
            icon: None,
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Sets the text shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the current paths. With more than one, the field shows only the names.
    pub fn value<P: AsRef<Path>>(mut self, paths: impl IntoIterator<Item = P>) -> Self {
        let paths = paths.into_iter();
        self.value = paths.map(|path| path.as_ref().to_owned()).collect();
        self
    }

    /// Asks for a folder instead of a file.
    pub fn folder(mut self, folder: bool) -> Self {
        self.accepts.folder = folder;
        self
    }

    /// Lets the user choose more than one.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.accepts.multiple = multiple;
        self
    }

    /// Replaces the icon of a file or of a folder.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus, clicks nor files.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the value as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called with the new paths when the user chooses them, and with none when the user
    /// clears the field.
    pub fn on_change(
        mut self,
        handler: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

fn describe(paths: &[PathBuf]) -> Option<SharedString> {
    match paths {
        [] => None,
        [path] => Some(path.display().to_string().into()),
        paths => {
            let name = |path: &PathBuf| {
                let name = path.file_name().unwrap_or(path.as_os_str());
                name.to_string_lossy().into_owned()
            };
            Some(paths.iter().map(name).collect::<Vec<_>>().join(", ").into())
        }
    }
}

impl RenderOnce for FileField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let asking = window.use_keyed_state((self.id.clone(), "asking"), cx, |_, _| false);
        let value = describe(&self.value);
        let keeps_the_end = self.value.len() == 1;
        let ring = cx.theme().colors.ring;
        let accepts = self.accepts;

        let field = PickerField {
            id: &self.id,
            label: self.label.clone(),
            placeholder: self.placeholder,
            content: value.clone().filter(|_| keeps_the_end).map(|path| {
                let path = div().text_ellipsis_start().child(path);
                path.into_any_element()
            }),
            value: value.clone(),
            icon: Some(self.icon.unwrap_or(if accepts.folder {
                IconName::Folder
            } else {
                IconName::File
            })),
            size: self.size,
            open: None,
            waiting: false,
            place: None,
            disabled: self.disabled,
            invalid: self.invalid,
        }
        .draw(&focus, window, cx)
        .role(Role::Button)
        .when_some(value.clone(), |this, value| this.aria_description(value))
        .debug_selector(|| "ruxtui-file-field".into());

        let host = div().relative().w_full();
        let Some(on_change) = self.on_change.filter(|_| !self.disabled) else {
            return host.child(field);
        };
        let (choose, clear) = (on_change.clone(), on_change.clone());
        let filled = value.is_some();
        let field = field
            .on_click(move |_, window, cx| accepts.ask(&asking, choose.clone(), window, cx))
            .when(filled, |this| {
                let clear = clear.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = &event.keystroke;
                    if !key.modifiers.modified()
                        && matches!(key.key.as_str(), "backspace" | "delete")
                    {
                        cx.stop_propagation();
                        clear(&[], window, cx);
                    }
                })
                // Room for the button, which is beside the field.
                .child(div().flex_none().size(rems(1.)))
            });
        let field = accepts.drop_on(field, move |style| style.border_color(ring), on_change);
        host.child(field).when(filled, |this| {
            this.child(picker_field::clear_button(
                &self.label,
                "ruxtui-file-field-clear",
                move |window, cx| {
                    window.focus(&focus, cx);
                    clear(&[], window, cx);
                },
                cx,
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{ExternalPaths, FileDropEvent, TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::components::testing::{click, draw, press};

    const FIELD: &str = "ruxtui-file-field";
    const CLEAR: &str = "ruxtui-file-field-clear";

    type Paths = Rc<RefCell<Vec<PathBuf>>>;

    fn open(
        cx: &mut TestAppContext,
        change: fn(FileField) -> FileField,
    ) -> (Paths, &mut VisualTestContext) {
        let paths = Paths::default();
        let state = paths.clone();
        let cx = draw(cx, move || {
            let field = FileField::new("source", "Source").value(&*state.borrow());
            let state = state.clone();
            div()
                .w(px(300.))
                .child(change(field).on_change(move |paths, window, _| {
                    *state.borrow_mut() = paths.to_vec();
                    window.refresh();
                }))
        });
        (paths, cx)
    }

    fn drop_paths(cx: &mut VisualTestContext, paths: &[PathBuf]) {
        let position = cx.debug_bounds(FIELD).expect("painted").center();
        cx.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths(paths.iter().cloned().collect()),
        });
        cx.simulate_event(FileDropEvent::Submit { position });
    }

    #[test]
    fn one_path_shows_whole_and_more_show_the_names() {
        assert_eq!(describe(&[]), None);
        let paths = [PathBuf::from("music/one.mp3"), PathBuf::from("two.mp3")];
        assert_eq!(describe(&paths[..1]).unwrap(), "music/one.mp3");
        assert_eq!(describe(&paths).unwrap(), "one.mp3, two.mp3");
    }

    #[gpui::test]
    fn a_click_and_the_keyboard_open_the_dialog(cx: &mut TestAppContext) {
        let (paths, cx) = open(cx, |field| field);
        click(cx, FIELD);
        cx.simulate_path_prompt_response(|options| {
            assert!(options.files && !options.directories && !options.multiple);
            Some(vec!["notes.txt".into()])
        });
        cx.run_until_parked();
        assert_eq!(*paths.borrow(), [PathBuf::from("notes.txt")]);

        press(cx, "enter");
        cx.simulate_path_prompt_response(|_| None);
        cx.run_until_parked();
        assert_eq!(paths.borrow().len(), 1, "a canceled dialog changes nothing");
    }

    #[gpui::test]
    fn opens_one_dialog_at_a_time(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |field| field.folder(true).multiple(true));
        click(cx, FIELD);
        click(cx, FIELD);
        cx.simulate_path_prompt_response(|options| {
            assert!(!options.files && options.directories && options.multiple);
            None
        });
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_paths());
        click(cx, FIELD);
        assert!(cx.did_prompt_for_paths());
    }

    #[gpui::test]
    fn the_button_and_the_keyboard_clear_it(cx: &mut TestAppContext) {
        let (paths, cx) = open(cx, |field| field);
        assert!(cx.debug_bounds(CLEAR).is_none(), "nothing to clear");
        for clear_with_key in [false, true] {
            *paths.borrow_mut() = vec!["notes.txt".into()];
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            if clear_with_key {
                press(cx, "delete");
            } else {
                click(cx, CLEAR);
            }
            assert!(paths.borrow().is_empty());
        }
        assert!(!cx.did_prompt_for_paths());
    }

    #[gpui::test]
    fn takes_what_is_dropped_if_it_is_of_its_kind(cx: &mut TestAppContext) {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let file = folder.join("Cargo.toml");

        let (paths, cx) = open(cx, |field| field);
        drop_paths(cx, std::slice::from_ref(&folder));
        assert!(paths.borrow().is_empty());
        drop_paths(cx, &[folder, file.clone(), file.clone()]);
        assert_eq!(*paths.borrow(), [file]);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (paths, cx) = open(cx, |field| {
            field.disabled(true).invalid(true).size(ControlSize::Sm)
        });
        click(cx, FIELD);
        press(cx, "tab enter");
        drop_paths(
            cx,
            &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")],
        );
        assert!(!cx.did_prompt_for_paths());
        assert!(paths.borrow().is_empty());
    }
}
