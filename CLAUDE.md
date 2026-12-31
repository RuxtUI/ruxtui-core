# RuxtUI Core

Component library for GPUI (`crates/ruxtui`) and its demo app (`apps/showcase`). Read `docs/design-direction.md` before adding or restyling a component.

## Language and writing

- Everything in this repository is in English: code, comments, docs, tests, UI copy, commit messages.
- Never use em dashes. Use a comma, a colon, parentheses or a new sentence.
- README: short and practical, with the sections Requirements, Technologies, Configuration, Installation and running, Other commands. Details go in `docs/`.

## Comments

- Do not write comments that restate the code. Prefer a better name.
- Comment only a reason the code cannot show: a GPUI limitation, a deliberate deviation, a surprising order.
- Public items need a short rustdoc comment (`missing_docs` is on). One line is usually enough. Add an example to each component.

## Design

- Take measurements and colors from `docs/design-direction.md`, the theme and the components that exist. Do not guess them.
- Colors come from `cx.theme()`, sizes from `tokens`. No hard-coded colors in components.
- Do not name other component libraries in code, comments, docs, commits or pull requests. RuxtUI stands on its own.
- Text at rest meets WCAG AA (4.5:1) in both themes. If a color fails it, change the color and note why.
- Every interactive component supports hover, pressed, keyboard focus, disabled, and has an accessible role and label.
- Look at the Showcase in light and dark before calling visual work done.

## Code

- Stateless components are `RenderOnce` builders. Use an `Entity` only when the component owns state, like `Input`.
- Controlled by default: the caller keeps the value and gets changes through a callback.
- Check that an API exists in the pinned GPUI version before using it.
- No speculative options, abstractions or dependencies. Add a component only when asked.
- When adding a component, also add its examples (one self-contained file each in `apps/showcase/src/examples`, listed in its `mod.rs`), tests and rustdoc example. The website runs and shows those files, so keep them short and free of Showcase helpers.

## Tests

- Test everything: every component, variant, state and interaction, and every bug fix.
- Line coverage stays at 90% or more. The coverage command below fails under it.
- Prefer behavior through a real window (`gpui::test`, simulated mouse and keyboard) over testing internals.
- Buttons and checkboxes activate on key release, so tests must send `KeyUpEvent` too.

## Commits

- Always write commit messages in English: subject and body. The same goes for branch names and pull requests.
- Follow [Conventional Commits](https://www.conventionalcommits.org): `feat: add the Tabs component`, `fix: keep focus inside the dialog`. Other types: `docs`, `test`, `refactor`, `chore`.
- Write the subject in the imperative, in lowercase, without a final period and up to 72 characters.
- Work goes to `develop`, with one commit per feature. `main` only receives what is ready to publish.
- One subject per commit. Say why in the body when the subject is not enough.

## Before finishing

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo llvm-cov --workspace --ignore-filename-regex "main\.rs" --fail-under-lines 90
```
