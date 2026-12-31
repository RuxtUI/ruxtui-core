# Contributing to RuxtUI

Thank you for helping. Everything in the project is in English: code, documentation, issues and commits.

## Before you start

- For a bug or a small fix, open a pull request.
- For a new component or a change to the public API, open an issue first, so we agree on the shape before you write it.
- Read [CLAUDE.md](CLAUDE.md). Its rules apply to people and to AI assistants.

You may use AI tools. You answer for the code you send: understand it, test it and keep it small.

## Set up

Install Rust with [rustup](https://rustup.rs), and what your system needs for [GPUI](https://gpui.rs/docs/). Then:

```bash
git clone https://github.com/RuxtUI/ruxtui-core
cd ruxtui-core
cargo run -p ruxtui-showcase
```

## Add a component

1. Read the [design direction](docs/design-direction.md) and look at a component like yours in the Showcase. Use the same measurements, colors and keys.
2. Create `crates/ruxtui/src/components/<name>.rs` and export it in `components/mod.rs`. `badge.rs` is a small example, `select.rs` a complete one.
3. Take colors from `cx.theme()` and sizes from `tokens`. Document every public item.
4. Make it work with the keyboard and give it a role and a name for screen readers.
5. Add at least one example in `apps/showcase/src/examples/<name>/` and list it in `examples/mod.rs`. The website shows the same file.
6. Add tests in `crates/ruxtui/tests/`: what it draws, the mouse, the keyboard and the disabled state.
7. Add a line under "Unreleased" in [CHANGELOG.md](CHANGELOG.md).

## Check your work

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Line coverage stays at 90% or more. Look at the component in the Showcase in both themes.

## Send it

- Open the pull request against `develop`, with one subject.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org): `feat: add the Tabs component`.
- By contributing, you agree that your work is under the [Apache License 2.0](LICENSE).
