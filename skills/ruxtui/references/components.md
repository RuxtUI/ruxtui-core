# Components

Pick by need. The API and the examples of each one are in `https://ruxtui.com/docs/components/<name>.md`.

## Actions

| Name | Use it for |
| --- | --- |
| `button` | Starts an action. `Button::icon_only` for an icon alone |
| `dropdown-button` | A main action with related ones in a menu |
| `button-group` | Buttons that belong together, joined |
| `toggle` | A button that stays pressed, such as bold |
| `toggle-group` | One or several of a few options, always visible |
| `copy-button` | Copies a text and confirms it |
| `link` | Opens an address or a page, inside a text |

## Forms

| Name | Use it for |
| --- | --- |
| `form` | A whole form from a list of fields, with checks and errors. The fastest way when the layout is one column |
| `field` | Label, help and error around any control. Use it for every control of a form |
| `label` | A label alone, when `Field` does not fit |
| `input` | One line of text |
| `input-group` | A text field with icons, text or buttons inside |
| `textarea` | Several lines of text |
| `code-editor` | Writing code, with line numbers and colors |
| `number-input` | A number, with buttons to step |
| `input-otp` | A code sent by email or by an application |
| `select` | One of a few options |
| `combobox` | One or several of many options, with a search |
| `autocomplete` | Free text with suggestions |
| `radio-group` | One option, with all of them in sight |
| `checkbox` | An option that is saved with the form |
| `switch` | A setting that changes at once |
| `slider` | A number where the exact value matters little |
| `rating` | A score in stars |
| `calendar` | A day or a range, always visible |
| `date-picker` | A day or a range, in a field |
| `time-field` | A time of the day |
| `color-picker` | A color |
| `file-field` | The path of a file or folder |
| `dropzone` | An area where files are dropped |
| `shortcut-input` | Records a keyboard shortcut |
| `questionnaire` | Short questions, one at a time |

## Data

| Name | Use it for |
| --- | --- |
| `table` | A short table |
| `data-table` | A large table: sorting, selection, columns that resize and cells that the user edits |
| `virtual-list` | Thousands of rows of any kind |
| `list-box` | A list to select from |
| `tree` | A hierarchy, such as folders |
| `sortable` | A list that the user puts in order |
| `item` | A row with title, description and actions |
| `description-list` | Names and values of one thing |
| `chart` | Bars, lines and areas |
| `pie-chart` | Parts of a whole |
| `card` | Content that belongs together |
| `badge` | A short state or category |
| `chip-group` | Entries that the user can remove |
| `avatar` | A person |
| `image` | A picture that keeps its proportion |
| `icon` | A Lucide icon |
| `carousel` | Slides, one or a few at a time |

## Text

| Name | Use it for |
| --- | --- |
| `typography` | Titles, paragraphs, lists and code |
| `code-block` | Code to read and copy |
| `diff` | What changed between two versions of a text |
| `markdown` | Text written in Markdown, such as an answer of an assistant |
| `selectable-text` | Text that the user selects and copies. `SelectionArea` around a page, `SelectableText` for one value |
| `kbd` | A key or a shortcut |

## Layers

| Name | Use it for |
| --- | --- |
| `dialog` | A task above the window |
| `alert-dialog` | A question before something that cannot be undone |
| `sheet` | A panel from an edge, for details or a form |
| `drawer` | A panel from the bottom that can be dragged down |
| `popover` | Any content next to a button |
| `hover-card` | A preview of what is behind a link |
| `tooltip` | The name of a control, or a short explanation |
| `dropdown-menu` | Actions that open from a button |
| `context-menu` | Actions on a right click |
| `command` | Search over the actions of the application |

## Feedback

| Name | Use it for |
| --- | --- |
| `toast` | Something that ended, in the corner for a few seconds |
| `alert` | Something the user must not miss, on the page |
| `notification-center` | What happened while the user was away |
| `desktop-notification` | A notice of the system, outside the window |
| `progress` | How much is done |
| `spinner` | Work without a known end |
| `shimmer` | A text while something goes on |
| `skeleton` | The shape of content that is loading |
| `empty-state` | A page without content yet |
| `status` | Online, away, offline |
| `trace` | The steps of a longer work, such as the ones of an assistant |
| `live-region` | A change that only screen readers need to hear |

## Navigation

| Name | Use it for |
| --- | --- |
| `sidebar` | The main navigation of an application |
| `navigation-menu` | A row of places that open panels |
| `tabs` | Panels that share a place |
| `breadcrumb` | The path to the page |
| `pagination` | The pages of a list |
| `nav-stack` | Pages that open one over the other, with a way back |
| `stepper` | The steps of a process |

## Window

| Name | Use it for |
| --- | --- |
| `title-bar` | The top of the window, with its buttons |
| `menubar` | File, Edit and View. `AppMenubar` for the menus of the application, native on macOS |
| `toolbar` | The main actions of the window |
| `document-tabs` | Open documents, as in an editor |
| `status-bar` | The state of the application, at the bottom |
| `find-bar` | Ctrl+F |
| `settings` | The settings, in pages with a search |
| `property-grid` | The properties of what is selected, as in a visual editor |
| `tool-window` | A small window that belongs to another |
| `window-frame` | Border and shadow on Linux |

## Layout

| Name | Use it for |
| --- | --- |
| `dock` | Panels that the user drags, splits and resizes, as in a code editor |
| `resizable` | Panels with a handle between them |
| `grid-layout` | Panels that the user moves and resizes, as in a dashboard |
| `scroll-area` | Content that does not fit |
| `group-box` | A box with a title |
| `separator` | A line between groups |
| `accordion` | Sections, usually one open |
| `collapsible` | One section that opens |

## Conversation

| Name | Use it for |
| --- | --- |
| `message-scroller` | Keeps the end in sight while messages arrive |
| `message` | One message, with its author |
| `bubble` | The balloon of a message |
| `prompt-input` | The field that sends, with its files |
| `attachment` | A file of a message |
| `marker` | A date or a note between messages |

## Easy to mix up

- `Select` for up to about ten options, `Combobox` for more, `RadioGroup` when the options need to be compared.
- `Switch` changes something now, `Checkbox` waits for the form to be saved.
- `Toast` may be missed, `Alert` may not.
- `Dialog` stops the work, `Sheet` and `Popover` stay beside it.
- `Table` draws every row, `DataTable` only the ones on screen.
- `Tabs` for parts of a page, `DocumentTabs` for documents that the user opens and closes.
