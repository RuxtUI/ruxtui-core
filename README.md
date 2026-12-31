# RuxtUI Core

[![CI](https://github.com/RuxtUI/ruxtui-core/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/RuxtUI/ruxtui-core/actions/workflows/ci.yml)

UI component library for GPUI, to build native desktop applications in Rust. Documentation: [ruxtui.com](https://ruxtui.com).

[![A server monitor and an AI assistant, two of the example applications](https://raw.githubusercontent.com/RuxtUI/ruxtui-core/main/docs/images/example-applications.png)](https://ruxtui.com/examples)

Try the [example applications](https://ruxtui.com/examples) in your browser, or [make your own theme](https://ruxtui.com/customize).

## Requirements

- Rust 1.100 (`rustup` installs it from `rust-toolchain.toml`)
- Windows: Visual Studio Build Tools with C++ and the Windows SDK
- macOS and Linux: [GPUI](https://gpui.rs/docs/) system dependencies

## Technologies

- Rust 2024 + GPUI 0.3
- Geist + Geist Mono (fonts that come with the library, OFL license)
- Lucide (embedded icons, ISC license)

## Configuration

There are no environment variables. To use the library in another GPUI project, add it to `Cargo.toml`:

```toml
[dependencies]
gpui = "0.3.0"
gpui_platform = "0.3.0"
ruxtui = "0.4.0"
```

Call `ruxtui::init(cx)` when the application starts and build each window from `ruxtui::app_root(cx)`.

## Installation and running

```bash
cargo run -p ruxtui-showcase        # opens the Showcase window
```

## Other commands

```bash
cargo check --workspace --all-targets     # type checking
cargo test --workspace                    # tests
cargo clippy --workspace --all-targets    # lint
cargo llvm-cov --workspace                # test coverage
cargo fmt --all                           # formatting
cargo doc -p ruxtui --no-deps --open      # API documentation
cargo build --release -p ruxtui-showcase  # production build

# browser build, used by the website (once: rustup target add wasm32-unknown-unknown)
cargo build --profile wasm --lib -p ruxtui-showcase --target wasm32-unknown-unknown
```
