# Design of a desktop application

What a person expects from a native application, and how to do it with RuxtUI.

## Layout

- A desktop window changes size all the time. Let the content grow with `flex_1().min_w_0()` and limit what gets hard to read: 640 to 720 pixels for text and forms.
- `min_w_0()` or `min_h_0()` is what lets a flex child shrink and scroll. When something pushes the window wider, it is usually missing.
- One region scrolls, not the whole window. Keep the title bar, toolbar and status bar in place and put the content in a `ScrollArea`.
- Put navigation on the left (`Sidebar`), actions of the page at the top right, and state of the application at the bottom (`StatusBar`).
- Set a minimum size for the window in `WindowOptions`.

## Spacing

Use `ruxtui::tokens::space`, which follows the font size that the user chose.

| Token | Size | Use |
| --- | --- | --- |
| `space::XS` | 4px | Between an icon and its text |
| `space::SM` | 8px | Between a label and its field, between buttons |
| `space::MD` | 12px | Inside a row or a small panel |
| `space::LG` | 16px | Inside a card, between fields |
| `space::XL` | 24px | Between sections, around a page |
| `space::XXL` | 40px | Between the large parts of a page |

Space separates groups better than lines and boxes. Do not put a card inside a card.

## Emphasis

- One primary button for each screen or dialog. The others are `ButtonVariant::Outline` or `Ghost`.
- `ButtonVariant::Destructive` only for what removes something.
- Secondary text uses `colors.muted_foreground`. Do not make it smaller and lighter at the same time.
- Color means something: `info`, `success`, `warning` and `destructive`. Always add a text or an icon, because not everyone sees the difference.

## Which layer

| Situation | Component |
| --- | --- |
| A task that needs an answer before going on | `Dialog` |
| Something is lost and cannot come back | `AlertDialog` |
| Details or a form beside the content | `Sheet` |
| A few options next to a button | `Popover` |
| Actions on one thing | `DropdownMenu`, and `ContextMenu` with the same actions |
| It worked, and nothing else is needed | `Toast` |
| Something the user must not miss | `Alert` on the page |
| The user is in another application | `DesktopNotification` |

When an action can be undone, do it at once and offer "Undo" in a toast. It is better than asking first.

## Keyboard

- Components already work with Tab, the arrows, Enter and Escape. Do not take these keys for something else.
- Give the frequent actions a shortcut and show it in the menu with `.shortcut(...)`.
- `secondary` is Ctrl on Windows and Linux, and Command on macOS.

## Texts

- A button says what happens: "Delete project", not "OK" or "Yes".
- An error says what to do: "Enter an email with an @.", not "Invalid value".
- An empty page says what goes there and has the button that creates the first one.
- Use sentence case, short words and no exclamation marks.
