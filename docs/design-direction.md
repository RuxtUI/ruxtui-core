# Design direction

What RuxtUI takes from shadcn/ui, GPUI Kit and Rust/UI, based on their sites and source code as of December 2026.

## The three references

| | shadcn/ui | GPUI Kit | Rust/UI |
|---|---|---|---|
| Target | React, web | GPUI, native | Leptos and Dioxus, web first |
| License | MIT | Apache-2.0 | MIT |
| Distribution | CLI copies source into the app | Crate | CLI copies source into the app |
| Strongest point | Visual defaults and composition | Depth: 75+ components, native testing | Rust ergonomics on the shadcn look |
| Weakest point for us | Not Rust | Large API surface: `button.rs` alone has 2,522 lines | Not GPUI |

GPUI Kit is the direct competitor: same framework, same GPUI version (0.3.0), far more components. RuxtUI does not win on quantity. It competes on closeness to shadcn/ui, a small API and code that is easy to read.

## What all three share

These are settled conventions, so RuxtUI follows them:

- A neutral black and white palette. Color carries meaning, such as an error.
- The same semantic names: `background`, `foreground`, `card`, `primary`, `secondary`, `muted`, `destructive`, `info`, `success`, `warning`, `border`, `input`, `ring`.
- Light and dark themes with equal care.
- The same variants: primary, secondary, outline, ghost, destructive, link.
- Lucide icons.
- Docs pages with a sidebar, a live preview, the code under it and a table of contents.
- `llms.txt` and Markdown pages for AI assistants.

## What RuxtUI takes from each

**shadcn/ui**

- Exact measurements from the "nova" style: 32px controls, 10px radius, 14px cards, 14/20px text, a 3px focus ring at 50%.
- Small composable parts: `CardHeader`, `CardContent`, `CardFooter`.
- Every radius derives from one theme value.

**GPUI Kit**

- Icons ship with the library and need no setup.
- Accessible roles, labels and keyboard support from the first version.
- Native interaction tests instead of screenshots alone.
- Real components compiled to WebAssembly inside the docs.

**Rust/UI**

- Preview and code side by side, with a copy button.
- Docs that read like shadcn/ui while showing idiomatic Rust.
- An automated check that keeps styles inside the design system (a later step).

## Deliberate differences

- `info` (blue), `success` (green) and `warning` (amber) do not exist in shadcn/ui. Badge, Alert, Toast and Status use them, always with text or an icon beside the color.
- `destructive` in the light theme is `#D4000A`, not `#E7000B`. The original has a contrast of about 4.0:1 on its own tint, under the 4.5:1 of WCAG AA.
- `Checkbox` and `Switch` include their label, so the whole row is clickable by default.
- The backdrop of a dialog or sheet is 40% black. The original is 10% plus a blur, which GPUI does not offer.
- A tooltip hides when the pointer leaves the control. The pointer cannot move onto the hint.
- Distribution is a normal crate for now. A copy-the-source CLI is a later decision.

## GPUI limits that affect the look

- Shadows are painted behind translucent fills, so focus rings are drawn as an outer border.
- There is no letter spacing, so large headings look slightly looser than on the web.
- Hover styles change at once: there are no built-in color transitions.
- GPUI does not animate elements that leave the tree. Dialogs stay in it until they fade out. Lists and tooltips close at once.
- An element cannot be scaled, so dialogs move by 8px where shadcn/ui zooms from 95%.

## Website plan

1. Home: one sentence, install command and a wall of real components.
2. Component pages: live preview, code, usage, examples and API, with a table of contents.
3. Live previews from the Showcase compiled to WebAssembly. Each file in `apps/showcase/src/examples` is both the running demo and the code on the page. The module is about 17 MB, or 5 MB with gzip, and each running module draws one full-page canvas, so a preview is an iframe.
4. Search, theme switch, `llms.txt` and Markdown versions of each page.

For comparison, shadcn/ui uses Next.js with Fumadocs, GPUI Kit uses Astro with Pagefind, and Rust/UI is written in Rust.
