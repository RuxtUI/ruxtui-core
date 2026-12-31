//! Every example is one self-contained file: the Showcase and the website run it
//! and show its source.

use gpui::{AnyView, App, prelude::*};

pub mod overview;

mod accordion {
    pub mod single;
}
mod alert {
    pub mod action;
    pub mod variants;
}
mod alert_dialog {
    pub mod confirmation;
    pub mod destructive;
}
mod attachment {
    pub mod states;
}
mod autocomplete {
    pub mod cities;
    pub mod email;
}
mod avatar {
    pub mod sizes;
}
mod badge {
    pub mod icon;
    pub mod variants;
}
mod breadcrumb {
    pub mod navigation;
}
mod bubble {
    pub mod reactions;
    pub mod variants;
}
mod button {
    pub mod disabled;
    pub mod icons;
    pub mod interaction;
    pub mod loading;
    pub mod sizes;
    pub mod variants;
}
mod button_group {
    pub mod actions;
    pub mod filled;
}
mod calendar {
    pub mod interaction;
    pub mod range;
}
mod card {
    pub mod composition;
    pub mod content;
}
mod carousel {
    pub mod several;
    pub mod tour;
}
mod chart {
    pub mod area;
    pub mod bars;
    pub mod line;
    pub mod stacked;
}
mod checkbox {
    pub mod disabled;
    pub mod interaction;
}
mod chip_group {
    pub mod filters;
    pub mod fixed;
}
mod code_block {
    pub mod file;
}
mod code_editor {
    pub mod file;
    pub mod problems;
}
mod collapsible {
    pub mod interaction;
}
mod color_picker {
    pub mod accent;
    pub mod opacity;
}
mod combobox {
    pub mod multiple;
    pub mod single;
}
mod command {
    pub mod dialog;
    pub mod inline;
}
mod context_menu {
    pub mod area;
    pub mod files;
}
mod copy_button {
    pub mod command;
}
mod data_table {
    pub mod editable;
    pub mod large;
    pub mod people;
}
mod date_picker {
    pub mod interaction;
    pub mod range;
}
mod description_list {
    pub mod order;
}
mod desktop_notification {
    pub mod export;
}
mod dialog {
    pub mod confirmation;
    pub mod form;
}
mod diff {
    pub mod file;
    pub mod live;
}
mod dock {
    pub mod workspace;
}
mod document_tabs {
    pub mod editor;
    pub mod overflow;
}
mod drawer {
    pub mod goal;
}
mod dropdown_button {
    pub mod actions;
    pub mod states;
}
mod dropdown_menu {
    pub mod actions;
    pub mod checkable;
}
mod dropzone {
    pub mod photos;
}
mod empty_state {
    pub mod action;
}
mod field {
    pub mod form;
    pub mod validation;
}
mod file_field {
    pub mod files;
    pub mod folder;
}
mod find_bar {
    pub mod text;
}
mod form {
    pub mod account;
}
mod grid_layout {
    pub mod dashboard;
}
mod group_box {
    pub mod settings;
}
mod hover_card {
    pub mod placement;
    pub mod profile;
}
mod icon {
    pub mod sizes;
}
mod image {
    pub mod fallback;
    pub mod ratios;
}
mod input {
    pub mod disabled;
    pub mod editing;
    pub mod sizes;
    pub mod validation;
}
mod input_group {
    pub mod addons;
    pub mod button;
}
mod input_otp {
    pub mod states;
    pub mod verification;
}
mod item {
    pub mod actions;
    pub mod variants;
}
mod kbd {
    pub mod shortcuts;
}
mod label {
    pub mod field;
}
mod link {
    pub mod address;
}
mod list_box {
    pub mod contacts;
    pub mod folders;
}
mod live_region {
    pub mod results;
}
mod markdown {
    pub mod document;
}
mod marker {
    pub mod history;
}
mod menubar {
    pub mod application;
    pub mod window;
}
mod message {
    pub mod answer;
    pub mod conversation;
}
mod message_scroller {
    pub mod chat;
}
mod nav_stack {
    pub mod account;
}
mod navigation_menu {
    pub mod places;
}
mod notification_center {
    pub mod list;
    pub mod popover;
}
mod number_input {
    pub mod interaction;
    pub mod states;
}
mod pagination {
    pub mod pages;
}
mod pie_chart {
    pub mod circle;
    pub mod ring;
}
mod popover {
    pub mod form;
    pub mod placement;
}
mod progress {
    pub mod values;
}
mod prompt_input {
    pub mod assistant;
}
mod property_grid {
    pub mod shape;
}
mod questionnaire {
    pub mod setup;
}
mod radio_group {
    pub mod disabled;
    pub mod interaction;
}
mod rating {
    pub mod disabled;
    pub mod interaction;
    pub mod read_only;
}
mod resizable {
    pub mod nested;
    pub mod sidebar;
}
mod scroll_area {
    pub mod horizontal;
    pub mod vertical;
}
mod screens {
    pub mod assistant;
    pub mod mail;
    pub mod monitor;
    pub mod preferences;
    pub mod sign_in;
    pub mod source_control;
}
mod selectable_text {
    pub mod article;
    pub mod value;
}
mod select {
    pub mod basic;
    pub mod disabled;
    pub mod sizes;
}
mod separator {
    pub mod horizontal;
    pub mod vertical;
}
mod settings {
    pub mod pages;
}
mod sheet {
    pub mod form;
    pub mod sides;
}
mod shimmer {
    pub mod thinking;
}
mod shortcut_input {
    pub mod recording;
}
mod sidebar {
    pub mod navigation;
    pub mod right;
}
mod skeleton {
    pub mod card;
}
mod slider {
    pub mod disabled;
    pub mod interaction;
}
mod sortable {
    pub mod tasks;
}
mod spinner {
    pub mod sizes;
}
mod status {
    pub mod people;
}
mod status_bar {
    pub mod editor;
}
mod stepper {
    pub mod checkout;
    pub mod vertical;
}
mod switch {
    pub mod disabled;
    pub mod interaction;
}
mod table {
    pub mod invoices;
}
mod tabs {
    pub mod panels;
}
mod textarea {
    pub mod message;
    pub mod states;
}
mod time_field {
    pub mod formats;
    pub mod hours;
}
mod title_bar {
    pub mod content;
}
mod toast {
    pub mod action;
    pub mod variants;
}
mod toggle {
    pub mod interaction;
    pub mod variants;
}
mod toggle_group {
    pub mod multiple;
    pub mod single;
}
mod tool_window {
    pub mod palette;
}
mod toolbar {
    pub mod editor;
    pub mod overflow;
    pub mod vertical;
}
mod tooltip {
    pub mod button;
    pub mod icon;
}
mod trace {
    pub mod assistant;
}
mod tree {
    pub mod files;
    pub mod lazy;
}
mod typography {
    pub mod article;
    pub mod variants;
}
mod virtual_list {
    pub mod jump;
    pub mod selection;
}
mod window_frame {
    pub mod window;
}

macro_rules! components {
    ($($component:ident, $title:literal, $intro:literal => {
        $($example:ident, $name:literal, $note:literal => $build:expr;)*
    })*) => {
        /// Every component, in the order of the sidebar.
        pub const COMPONENTS: &[Component] = &[$(Component {
            title: $title,
            intro: $intro,
            examples: &[$({
                use $component::$example::Example as View;
                Example {
                    id: concat!(stringify!($component), "/", stringify!($example)),
                    title: $name,
                    note: $note,
                    file: include_str!(concat!(
                        stringify!($component), "/", stringify!($example), ".rs"
                    )),
                    build: |cx| {
                        let build: fn(&mut gpui::Context<View>) -> View = $build;
                        cx.new(build).into()
                    },
                }
            },)*],
        },)*];
    };
}

pub struct Component {
    pub title: &'static str,
    pub intro: &'static str,
    pub examples: &'static [Example],
}

pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    pub note: &'static str,
    file: &'static str,
    pub build: fn(&mut App) -> AnyView,
}

impl Example {
    /// The file without its tests.
    pub fn source(&self) -> &'static str {
        let end = self.file.find("#[cfg(test)]").unwrap_or(self.file.len());
        self.file[..end].trim_end()
    }
}

/// A complete application, built only with components of the library.
pub struct Screen {
    pub id: &'static str,
    pub title: &'static str,
    pub build: fn(&mut App) -> AnyView,
}

pub const SCREENS: &[Screen] = &[
    Screen {
        id: "screens/monitor",
        title: "Server monitor",
        build: |cx| cx.new(|_| screens::monitor::Monitor::default()).into(),
    },
    Screen {
        id: "screens/source_control",
        title: "Source control",
        build: |cx| cx.new(screens::source_control::SourceControl::new).into(),
    },
    Screen {
        id: "screens/assistant",
        title: "Assistant",
        build: |cx| cx.new(screens::assistant::Assistant::new).into(),
    },
    Screen {
        id: "screens/mail",
        title: "Mail",
        build: |cx| cx.new(screens::mail::Mail::new).into(),
    },
    Screen {
        id: "screens/preferences",
        title: "Preferences",
        build: |cx| cx.new(screens::preferences::Preferences::new).into(),
    },
    Screen {
        id: "screens/sign_in",
        title: "Sign in",
        build: |cx| cx.new(screens::sign_in::SignIn::new).into(),
    },
];

/// Builds the example with this id, such as `button/sizes` or `screens/mail`, or the
/// `overview`.
#[cfg_attr(not(any(test, target_family = "wasm")), expect(dead_code))]
pub fn build(id: &str, cx: &mut App) -> Option<AnyView> {
    if id == "overview" {
        return Some(cx.new(overview::Overview::new).into());
    }
    if let Some(screen) = SCREENS.iter().find(|screen| screen.id == id) {
        return Some((screen.build)(cx));
    }
    COMPONENTS
        .iter()
        .flat_map(|component| component.examples)
        .find(|example| example.id == id)
        .map(|example| (example.build)(cx))
}

components! {
    accordion, "Accordion", "Sections that open and close in a column." => {
        single, "One at a time", "The caller closes the others." => |_| View::default();
    }
    alert, "Alert", "A message that stays on the page." => {
        variants, "Variants", "The destructive one is for problems that block the user." => |_| View;
        action, "With an action", "Offer the next step when there is one." => |_| View;
    }
    alert_dialog, "Alert Dialog", "A question the user must answer before going on." => {
        destructive, "Destructive", "Focus starts on the button that changes nothing." => |_| View::default();
        confirmation, "Confirmation", "For an action that is not destructive, the main button is primary." => |_| View::default();
    }
    attachment, "Attachment", "File that goes with a message or with a form." => {
        states, "States", "Ready, on its way and failed." => |_| View;
    }
    autocomplete, "Autocomplete", "A text field that suggests how to go on while you type." => {
        cities, "Free text", "The user can pick a suggestion or write something else." => View::new;
        email, "Suggestions from the text", "The list is built from what the user types, so it is not filtered again." => View::new;
    }
    avatar, "Avatar", "A picture of a person, or their initials." => {
        sizes, "Sizes", "The initials come from the first and the last word of the name." => |_| View;
    }
    badge, "Badge", "A short label for status or category." => {
        variants, "Variants", "Color supports the text, so the label must make sense on its own." => |_| View;
        icon, "With icon", "Use an icon to make a status faster to recognize." => |_| View;
    }
    breadcrumb, "Breadcrumb", "The path to the current page." => {
        navigation, "Navigation", "The last item is the current page." => |_| View::default();
    }
    bubble, "Bubble", "Balloon with one part of a conversation." => {
        variants, "Variants", "The strongest is for what the user of the app wrote." => |_| View;
        reactions, "Reactions", "They hang over the bottom edge." => |_| View;
    }
    button, "Button", "Starts an action, by mouse or keyboard." => {
        variants, "Variants", "Keep one primary button per screen area. The others step back." => |_| View;
        sizes, "Sizes", "Heights match the text field and the select of the same size." => |_| View;
        icons, "Icons", "An icon-only button still needs a label for screen readers." => |_| View;
        interaction, "Interaction", "Click the button, or reach it with Tab and press Enter or Space." => |_| View::default();
        disabled, "Disabled", "Takes neither focus nor clicks." => |_| View;
        loading, "Loading", "Shows a spinner and ignores clicks until the work ends." => |_| View::default();
    }
    button_group, "Button Group", "Related buttons joined in one row." => {
        actions, "Actions", "Outline buttons share their borders." => |_| View;
        filled, "With a menu button", "Filled buttons keep a thin gap." => |_| View;
    }
    calendar, "Calendar", "Picks a day or a range of days in a month." => {
        interaction, "One day", "Days before today cannot be picked. The arrows move through the days." => |_| View::default();
        range, "Range", "The first pick starts the range and the second one ends it." => |_| View::default();
    }
    card, "Card", "Groups related content and its actions." => {
        composition, "Composition", "Header, content and footer are optional and accept any element." => View::new;
        content, "Content only", "Without a header or footer, it is a plain surface." => |_| View;
    }
    carousel, "Carousel", "A row of slides that shows one or a few at a time." => {
        tour, "One at a time", "The arrow keys work while the focus is inside." => |_| View::default();
        several, "Several at a time", "The slides share the width." => |_| View::default();
    }
    chart, "Chart", "Bars, lines or areas over a list of categories." => {
        bars, "Bars", "Point at a month, or use the arrow keys, to see its values." => |_| View;
        stacked, "Stacked bars", "They show the total and what it is made of." => |_| View;
        line, "Line", "For how something changes." => |_| View;
        area, "Area", "Like a line, with weight on the amount." => |_| View;
    }
    checkbox, "Checkbox", "Turns an option on or off." => {
        interaction, "Interaction", "The label is part of the target. Space and Enter toggle it too." => |_| View::default();
        disabled, "Disabled", "Keeps showing its value, but takes neither focus nor clicks." => |_| View;
    }
    chip_group, "Chip Group", "Short entries that the user can remove." => {
        filters, "Filters", "Remove one with a click, or with Delete when it has the focus." => |_| View::default();
        fixed, "Fixed and disabled", "Chips that cannot be removed have no button." => |_| View;
    }
    code_block, "Code Block", "Shows code to read and copy." => {
        file, "File", "With the name of the file, line numbers and colors. A long line scrolls to the side." => |_| View;
    }
    code_editor, "Code Editor", "Edits code, with line numbers and the colors of any highlighter." => {
        file, "File", "Tab indents. Press Escape and then Tab to leave." => View::new;
        problems, "Problems", "Marks go over the colors of the code." => View::new;
    }
    collapsible, "Collapsible", "A section that opens and closes." => {
        interaction, "Open and close", "Click, Enter or Space on the title." => |_| View::default();
    }
    color_picker, "Color Picker", "A field that picks any color." => {
        accent, "With ready colors", "The code in the field can also be typed or pasted." => |_| View::default();
        opacity, "Opacity", "A second bar sets how opaque the color is." => |_| View::default();
    }
    combobox, "Combobox", "Picks one option or several from a list with a search." => {
        single, "One option", "Type to search. The button on the right clears the choice." => |_| View::default();
        multiple, "Several options", "The list stays open, and picking an option again removes it." => |_| View::default();
    }
    command, "Command", "Search field over a list of actions." => {
        dialog, "Dialog", "Press Ctrl+K, or Command+K on a Mac. Escape closes it." => View::new;
        inline, "Inline", "The arrows move while you type, and Enter runs the item." => |_| View::default();
    }
    context_menu, "Context Menu", "Menu of actions that opens with a right click." => {
        files, "Files", "Right-click a file, or reach it with Tab and press Shift+F10." => |_| View::default();
        area, "Area", "The menu opens at the pointer, and another right click moves it." => |_| View::default();
    }
    copy_button, "Copy Button", "Copies a text and confirms it." => {
        command, "Command", "The check mark goes away after two seconds." => |_| View;
    }
    data_table, "Data Table", "A table for large lists, with sorting, selection and columns that resize." => {
        people, "Sort, filter and select", "Sort by a column, select rows with their checkboxes and filter with an Input." => View::new;
        editable, "Edit the cells", "Enter, F2, a double click or typing open a field. Tab saves and goes to the next cell." => |_| View::default();
        large, "Ten thousand rows", "Only the rows on screen are built. Drag the edge of a column to resize it." => |_| View::default();
    }
    date_picker, "Date Picker", "Picks a date or a range in a calendar that opens below the field." => {
        interaction, "One day", "Picking a day closes the calendar. The text of the date is up to you." => |_| View::default();
        range, "Range", "The calendar stays open until the second pick." => |_| View::default();
    }
    description_list, "Description List", "Names and values." => {
        order, "Details", "Long values wrap." => |_| View;
    }
    desktop_notification, "Desktop Notification", "Notice from the system, which the user sees outside the window too." => {
        export, "End of a task", "A click brings the window back. The browser shows none." => |_| View::default();
    }
    dialog, "Dialog", "Asks for attention or input above the page." => {
        form, "With a form", "Focus starts on the first control and goes back to the button on close." => View::new;
        confirmation, "Confirmation", "Say what happens, and name the action on the button." => |_| View::default();
    }
    diff, "Diff", "Shows what changed between two versions of a text." => {
        file, "File", "With the name of the file and how many lines changed. Lines far from a change are left out." => |_| View;
        live, "While typing", "It compares again when one of the texts changes." => View::new;
    }
    dock, "Dock", "Panels that the user arranges, as in a code editor." => {
        workspace, "Workspace", "Drag a tab to another row, or to an edge of a group to split it. Alt+Shift and an arrow do it with the keyboard." => |_| View::default();
    }
    document_tabs, "Document Tabs", "The open documents of an editor or a browser." => {
        editor, "Editor", "Tabs close, move and show changes that are not saved." => |_| View::default();
        overflow, "Many documents", "The row scrolls and keeps the active tab in sight." => |_| View::default();
    }
    drawer, "Drawer", "A panel that comes from the bottom and that you can drag down to close." => {
        goal, "Set a goal", "Drag it by the bar or by the title. Escape closes it too." => |_| View::default();
    }
    dropdown_button, "Dropdown Button", "A main action joined to a menu of related ones." => {
        actions, "Main action and menu", "Tab stops at both halves. Down opens the menu from the second one." => |_| View::default();
        states, "Variants, sizes and states", "The second half follows the main button." => |_| View;
    }
    dropdown_menu, "Dropdown Menu", "Menu of actions that opens from a button." => {
        actions, "Actions and submenu", "Move with the arrows or type the first letters. Right opens a submenu." => |_| View::default();
        checkable, "Checkboxes and radio items", "Space changes a value and leaves the menu open." => |_| View::default();
    }
    dropzone, "Dropzone", "Area that takes files dropped on it." => {
        photos, "Files", "Drop some files, or click to open the dialog of the system." => |_| View::default();
    }
    empty_state, "Empty State", "What a page shows when it has no content yet." => {
        action, "With actions", "Say why it is empty and what to do next." => |_| View;
    }
    field, "Field", "A control with its label, help text and error." => {
        validation, "Validation", "The error takes the place of the help text." => View::new;
        form, "Form", "Every control works with the keyboard." => View::new;
    }
    file_field, "File Field", "Field that keeps the path of a file or of a folder." => {
        folder, "Folder", "A long path loses its start, so the name stays visible." => |_| View::default();
        files, "More than one file", "The dialog lets the user choose many. Files can also be dropped on it." => |_| View::default();
    }
    find_bar, "Find Bar", "Searches the content of the window, like Ctrl+F in a browser." => {
        text, "In a text", "Enter goes to the next result and Shift+Enter to the previous one." => View::new;
    }
    form, "Form", "Builds a whole form from a list of fields, checks it and says what is wrong." => {
        account, "Account", "Try to send it empty: the errors show, and the focus goes to the first one." => View::new;
    }
    grid_layout, "Grid Layout", "Panels that the user moves and resizes, as in a dashboard." => {
        dashboard, "Dashboard", "Drag a title to move a panel and a corner to resize it. The arrows do the same, with Shift to resize." => |_| View::default();
    }
    group_box, "Group Box", "An outlined box with a title." => {
        settings, "Settings", "Groups controls about the same subject." => |_| View::default();
    }
    hover_card, "Hover Card", "Previews what a link leads to." => {
        profile, "Profile", "Rest the pointer on the name, or reach it with Tab. Escape closes the card." => |_| View;
        placement, "Side and alignment", "It moves to the opposite side when there is no room." => |_| View;
    }
    icon, "Icon", "A Lucide icon, drawn in the color of the text." => {
        sizes, "Sizes and color", "Icons are decoration for screen readers, so keep the meaning in the text." => |_| View;
    }
    image, "Image", "A picture that keeps its proportion." => {
        ratios, "Proportions", "The height follows the width, and what does not fit is cut." => |_| View::default();
        fallback, "Fallback", "An image that fails keeps its space and shows its description." => |_| View;
    }
    input, "Input", "A single line of editable text." => {
        editing, "Editing", "Supports selection, clipboard, word navigation and input methods." => View::new;
        validation, "Validation", "The application decides what is valid. The field shows it." => View::new;
        sizes, "Sizes", "The same scale as the button." => View::new;
        disabled, "Disabled", "Takes neither focus nor edits." => View::new;
    }
    input_group, "Input Group", "A text field with icons, text or buttons inside its outline." => {
        addons, "Icons, text and keys", "A click on them focuses the field." => View::new;
        button, "Button", "Copies the text of the field." => View::new;
    }
    input_otp, "Input OTP", "A field for a code of a fixed length, such as one sent by email." => {
        verification, "Verification", "It is checked when the last slot is filled. Paste a whole code at once." => View::new;
        states, "Letters and disabled", "A code can have one group of slots or several." => View::new;
    }
    item, "Item", "A row with a title, a description and actions." => {
        variants, "Variants", "Default, outline and muted." => |_| View;
        actions, "With an action", "Any element can go before and after the text." => |_| View;
    }
    kbd, "Kbd", "A keyboard key or a shortcut." => {
        shortcuts, "Shortcuts", "Shows Command on a Mac and Ctrl on other systems." => |_| View;
    }
    label, "Label", "Names a form control." => {
        field, "With a field", "Click the text to focus the field." => View::new;
    }
    link, "Link", "Text that opens an address or a screen." => {
        address, "Address", "Opens in the browser of the system." => |_| View;
    }
    list_box, "List Box", "List of items to select from, with sections and search." => {
        folders, "Sections", "The arrows select, Enter or a double click open. Disabled items are skipped." => |_| View::default();
        contacts, "Search and several selections", "Space, a click or Enter add and remove a contact. The search ignores case and accents." => |_| View::default();
    }
    live_region, "Live Region", "Text that screen readers announce when it changes." => {
        results, "Search results", "Type to change the count. A screen reader says it while the focus stays in the field." => View::new;
    }
    markdown, "Markdown", "Text written in Markdown, with the look of the other components." => {
        document, "Document", "Titles, lists, quotes, code, tables and links." => |_| View;
    }
    marker, "Marker", "A quiet note between messages or entries." => {
        history, "History", "A line above, a line at the sides, or the text alone." => |_| View;
    }
    menubar, "Menubar", "The File, Edit and View menus of a desktop window." => {
        window, "Menus of a window", "With a menu open, Left, Right and the pointer go to the next one." => |_| View::default();
        application, "Menus of the application", "Described once. On macOS they are at the top of the screen, not here. Copy and the others work on the field that has the focus." => View::new;
    }
    message, "Message", "One message of a conversation." => {
        conversation, "Conversation", "Who wrote it decides the side. Bubbles of the same author go together." => |_| View;
        answer, "Answer of an assistant", "A long answer has no bubble and takes the whole width." => |_| View;
    }
    message_scroller, "Message Scroller", "Conversation that stays at its end while messages arrive." => {
        chat, "Chat", "Scroll up and it stops following. The button goes back to the end." => View::new;
    }
    nav_stack, "Nav Stack", "Opens pages one over the other, with a way back." => {
        account, "Account", "Open Security and then Devices. The button goes back one page at a time." => |_| View::default();
    }
    navigation_menu, "Navigation Menu", "The main places of an application, with panels of links." => {
        places, "Music", "Click an item, or use the arrow keys, Enter and Escape." => |_| View::default();
    }
    notification_center, "Notification Center", "What happened while the user was not looking, with what is new marked." => {
        list, "List", "The arrows move, Enter opens and Delete dismisses." => |_| View::default();
        popover, "In a popover", "A bell opens it. What is new shows on the button." => |_| View::default();
    }
    number_input, "Number Input", "A field for a number, with buttons to lower and raise it." => {
        interaction, "Quantity", "The arrows move one step and Page Up and Page Down move ten. Typed numbers are checked when you leave the field." => View::new;
        states, "Decimals and disabled", "A button is disabled at its limit." => View::new;
    }
    pagination, "Pagination", "Moves through the pages of a list." => {
        pages, "Pages", "The buttons keep their place near the ends." => |_| View::default();
    }
    pie_chart, "Pie Chart", "Circle that shows how a whole is divided." => {
        ring, "Ring", "The middle has room for the total." => |_| View;
        circle, "Circle", "The legend has the share of each part." => |_| View;
    }
    popover, "Popover", "Content that opens next to a button." => {
        form, "With controls", "Focus moves in when it opens. Escape or a click outside closes it." => View::new;
        placement, "Side and alignment", "It moves to the opposite side when there is no room." => |_| View::default();
    }
    progress, "Progress", "Shows how much of a task is done." => {
        values, "Values", "The bar fills the width of its container." => |_| View;
    }
    prompt_input, "Prompt Input", "Field for a message to a person or to an assistant." => {
        assistant, "With a file", "Enter sends and Shift+Enter starts a new line. The answer takes four seconds here." => View::new;
    }
    property_grid, "Property Grid", "Shows the properties of what is selected, to change them in place." => {
        shape, "Shape", "Click a title to open or close its group. Each property has the control that fits it." => View::new;
    }
    questionnaire, "Questionnaire", "Short questions, one at a time." => {
        setup, "Set up", "The keys 1 to 9 pick a choice." => View::new;
    }
    radio_group, "Radio Group", "Picks one option and shows all of them." => {
        interaction, "Selection", "Tab stops once in the group and the arrows select." => |_| View::default();
        disabled, "Disabled", "The selected option stays visible." => |_| View;
    }
    rating, "Rating", "A score shown as stars." => {
        interaction, "Selection", "The pointer previews the score. Tab stops once and the arrows select." => |_| View::default();
        read_only, "Read only", "Without a change handler it can show part of a star." => |_| View;
        disabled, "Disabled", "Keeps showing its value, but takes neither focus nor clicks." => |_| View;
    }
    resizable, "Resizable", "Panels with handles that change their sizes." => {
        sidebar, "Sidebar", "Drag the line, or focus it and use the arrows. Enter collapses the files." => |_| View::default();
        nested, "Nested", "A group can be the content of a panel." => |_| View::default();
    }
    scroll_area, "Scroll Area", "Scrolls content that does not fit." => {
        vertical, "Vertical", "Drag the thumb, click the track, or focus the area and use the arrows." => |_| View;
        horizontal, "Horizontal", "The content is as wide as it needs to be." => |_| View;
    }
    selectable_text, "Selectable Text", "Text that the user selects and copies, alone or across a whole area." => {
        article, "Area", "Drag across the texts, or press Tab and use Shift with the arrows. Links still open with a click." => |_| View;
        value, "One text", "Each one has its own selection. A double click selects a word and a triple click the line." => |_| View;
    }
    select, "Select", "Picks one option from a list." => {
        basic, "Basic", "Works with the arrows, Home, End, Enter, Escape and the first letter of an option." => |_| View::default();
        sizes, "Sizes", "The same scale as the button and the text field." => |_| View;
        disabled, "Disabled", "Keeps showing its value, but takes neither focus nor clicks." => |_| View;
    }
    separator, "Separator", "Divides groups of content." => {
        horizontal, "Horizontal", "Fills the width of its container." => |_| View;
        vertical, "Vertical", "Fills the height of its row." => |_| View;
    }
    settings, "Settings", "The settings of an application, in pages that the user can search." => {
        pages, "Pages", "Type in the field to search every page." => View::new;
    }
    sheet, "Sheet", "A panel that slides in from an edge of the window." => {
        form, "With a form", "Focus starts on the first control and goes back to the button on close." => View::new;
        sides, "Sides and long content", "Content that does not fit scrolls between the title and the footer." => |_| View::default();
    }
    shimmer, "Shimmer", "Text with a light that passes over it while something goes on." => {
        thinking, "Thinking", "The light stands still when the user asks for less motion." => |_| View;
    }
    shortcut_input, "Shortcut Input", "Records a keyboard shortcut for the settings of an application." => {
        recording, "Recording", "Two commands that cannot share a shortcut." => |_| View::default();
    }
    sidebar, "Sidebar", "The navigation column of an application." => {
        navigation, "Navigation", "The button collapses it to icons. Settings then opens its pages in a menu." => |_| View::default();
        right, "On the right", "It starts collapsed. Hover an icon, or reach it with Tab, to see its name." => |_| View::default();
    }
    skeleton, "Skeleton", "Holds the place of content that is still loading." => {
        card, "Profile", "Copy the shape of the content, so that nothing moves when it arrives." => |_| View;
    }
    slider, "Slider", "Picks a number by dragging." => {
        interaction, "Dragging", "The arrows, Page Up, Page Down, Home and End also move it." => |_| View::default();
        disabled, "Disabled", "It takes neither focus nor clicks." => |_| View;
    }
    sortable, "Sortable", "List that the user puts in order." => {
        tasks, "Tasks", "Drag a handle, or focus it and press Up or Down." => |_| View::default();
    }
    spinner, "Spinner", "Shows that work is going on." => {
        sizes, "Sizes and color", "The label is for screen readers." => |_| View;
    }
    status, "Status", "The state of a person, a device or a service." => {
        people, "People", "The name is always beside the dot." => |_| View;
    }
    status_bar, "Status Bar", "A thin bar at the bottom of a window with the state of the application." => {
        editor, "Code editor", "The indentation is a button. The other items are plain text." => |_| View::default();
    }
    stepper, "Stepper", "Shows the steps of a process and how far the user is." => {
        checkout, "Checkout", "Choose a step to go back. The steps ahead open one at a time." => |_| View::default();
        vertical, "Vertical", "Without a change handler it only shows progress. A cross marks the step with an error." => |_| View;
    }
    switch, "Switch", "Turns a setting on or off at once." => {
        interaction, "Interaction", "The label is part of the target. Space and Enter flip it too." => |_| View::default();
        disabled, "Disabled", "Keeps showing its value, but takes neither focus nor clicks." => |_| View;
    }
    table, "Table", "Rows of data under named columns." => {
        invoices, "Invoices", "Columns share the width or have their own." => |_| View;
    }
    tabs, "Tabs", "Panels that share the same place." => {
        panels, "Panels", "The arrows move through the tabs and open them." => |_| View::default();
    }
    textarea, "Textarea", "Several lines of editable text." => {
        message, "Message", "It grows up to six rows and then scrolls. Ctrl+Enter or Cmd+Enter submits." => View::new;
        states, "Invalid and disabled", "The application decides what is valid. A disabled field takes neither focus nor edits." => View::new;
    }
    time_field, "Time Field", "A field for a time of the day, edited one part at a time." => {
        hours, "Opening hours", "Type the digits, or change a part with Up and Down." => |_| View::default();
        formats, "Formats and disabled", "Hours up to 12 with AM or PM, or a time with seconds." => |_| View::default();
    }
    title_bar, "Title Bar", "The top of a window, drawn by the application." => {
        content, "Content", "The empty parts of the bar move this window. In the browser there is no window to move or close." => View::new;
    }
    toast, "Toast", "A short notice that leaves by itself." => {
        variants, "Variants", "The icon tells them apart. The destructive one interrupts a screen reader." => |_| View;
        action, "With an action", "The notice waits while the pointer is over it. Click the button inside it to undo." => |_| View::default();
    }
    toggle, "Toggle", "A button that stays pressed." => {
        interaction, "Pressed state", "Click, Enter or Space press it and release it." => |_| View::default();
        variants, "Variants", "Default, pressed, outline and disabled." => |_| View;
    }
    toggle_group, "Toggle Group", "A row of related toggles." => {
        multiple, "Many at a time", "Each toggle keeps its own value." => |_| View::default();
        single, "One at a time", "The caller releases the others." => |_| View::default();
    }
    tool_window, "Tool Window", "Small window with tools for another one." => {
        palette, "Palette", "It closes together with the window that opened it. In the browser there is a single window." => |_| View;
    }
    toolbar, "Toolbar", "The main actions of a window, in a row or a column." => {
        editor, "Text editor", "Tab stops once. The arrows move through the actions." => View::new;
        overflow, "Little room", "What does not fit goes to the menu at the end." => |_| View::default();
        vertical, "Column", "Up and Down move, and the tooltips name the tools." => |_| View::default();
    }
    tooltip, "Tooltip", "Explains a control on hover or keyboard focus." => {
        button, "On a button", "Hover the button, or reach it with Tab. Escape hides the hint." => |_| View;
        icon, "On icons", "Useful where the control has no visible text." => |_| View;
    }
    trace, "Trace", "What a longer work did, step by step." => {
        assistant, "Answer of an assistant", "Click the first step to see what it found." => |_| View::default();
    }
    tree, "Tree", "A hierarchy that opens and closes, such as files in folders." => {
        files, "Files", "Folders and files with their icons. Enter or a double click activates a node." => |_| View::default();
        lazy, "Loading on demand", "The children arrive a second after the branch first opens." => |_| View::default();
    }
    typography, "Typography", "Titles, paragraphs, lists and code for screens with text." => {
        article, "Article", "The level of a heading is also what screen readers use to move." => |_| View;
        variants, "Texts", "The variants of a paragraph, and a list without an order." => |_| View;
    }
    virtual_list, "Virtual List", "A list that only draws the rows on screen." => {
        selection, "Selection", "Ten thousand rows with one selected. Enter or a double click opens it." => |_| View::default();
        jump, "Scroll to a row", "A plain list that the caller scrolls with a handle." => |_| View::default();
    }
    window_frame, "Window Frame", "The border, shadow and resize edges of a window on Linux." => {
        window, "Window", "Opens a window with its own title bar." => |_| View;
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Render, TestAppContext, Window, div};
    use ruxtui::app_root;

    use super::*;

    struct Host(AnyView);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            app_root(cx).child(div().child(self.0.clone()))
        }
    }

    #[gpui::test]
    fn every_example_renders_and_shows_its_source(cx: &mut TestAppContext) {
        cx.update(|cx| ruxtui::init(cx).unwrap());
        for example in COMPONENTS.iter().flat_map(|component| component.examples) {
            let view = cx.update(|cx| build(example.id, cx)).expect(example.id);
            cx.add_window_view(|_, _| Host(view));
            assert!(example.source().contains("use ruxtui::"), "{}", example.id);
            assert!(!example.source().contains("test"), "{}", example.id);
        }
    }

    #[gpui::test]
    fn every_screen_renders(cx: &mut TestAppContext) {
        cx.update(|cx| ruxtui::init(cx).unwrap());
        for screen in SCREENS {
            let view = cx.update(|cx| build(screen.id, cx)).expect(screen.id);
            cx.add_window_view(|_, _| Host(view));
        }
    }

    #[gpui::test]
    fn finds_the_overview_but_not_unknown_ids(cx: &mut TestAppContext) {
        cx.update(|cx| ruxtui::init(cx).unwrap());
        assert!(cx.update(|cx| build("overview", cx)).is_some());
        assert!(cx.update(|cx| build("button/missing", cx)).is_none());
    }
}
