# Design direction

How RuxtUI looks and behaves, and why. Read it before adding or restyling a component.

## Principles

- A neutral black and white palette. Color carries meaning, such as an error.
- Semantic color names: `background`, `foreground`, `card`, `primary`, `secondary`, `muted`, `destructive`, `info`, `success`, `warning`, `border`, `input`, `ring`.
- Light and dark themes with equal care.
- The same variants everywhere: primary, secondary, outline, ghost, destructive, link.
- Small composable parts, such as `CardHeader`, `CardContent` and `CardFooter`.
- A small API and code that is easy to read.
- Accessible roles, labels and keyboard support from the first version of a component.
- Lucide icons and the Geist font ship with the library and need no setup.

## Measurements

- 32px controls, 14px cards, 14/20px text and a 3px focus ring at 50%.
- A base radius of 10px. Every other radius derives from it.

## Decisions

- `info` (blue), `success` (green) and `warning` (amber) always have text or an icon beside the color. Badge, Alert, Toast and Status use them.
- `destructive` in the light theme is `#D4000A`. A lighter red misses the 4.5:1 of WCAG AA on its own tint.
- `Checkbox` and `Switch` include their label, so the whole row is clickable by default.
- The backdrop of a dialog or sheet is 40% black, because GPUI cannot blur what is behind it.
- A tooltip hides when the pointer leaves the control. The pointer cannot move onto the hint.
- RuxtUI is a normal crate. A CLI that copies the source is a later decision.

## GPUI limits that affect the look

- Shadows are painted behind translucent fills, so focus rings are drawn as an outer border.
- There is no letter spacing, so large headings look slightly looser than on the web.
- Hover styles change at once: there are no built-in color transitions.
- GPUI does not animate elements that leave the tree. Dialogs stay in it until they fade out. Lists and tooltips close at once.
- An element cannot be scaled, so dialogs move by 8px instead of zooming.

## Website

1. Home: one sentence, install command and a wall of real components.
2. Component pages: live preview, code with a copy button, usage, examples and API, with a table of contents.
3. Live previews from the Showcase compiled to WebAssembly. Each file in `apps/showcase/src/examples` is both the running demo and the code on the page. The module is about 17 MB, or 5 MB with gzip, and each running module draws one full-page canvas, so a preview is an iframe.
4. Search, theme switch, `llms.txt` and Markdown versions of each page.
