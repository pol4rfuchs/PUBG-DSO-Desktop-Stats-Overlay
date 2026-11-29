# Contributing

Thanks for your interest in improving PUBG/DSO Desktop Stats Overlay!

## Setup

```bash
cd pubg-overlay
cargo run
```

## Making changes

1. Fork the repo and create a branch from `main`.
2. Make your changes in `pubg-overlay/` (Rust backend in `src/`, UI in `ui/`).
3. Test locally with `cargo run` (and `cargo clippy` / `cargo test`) before opening a PR.
4. Keep commits small and descriptive.

## Building a Windows executable locally

```bash
cd pubg-overlay
cargo build --release
```

The executable will be at `pubg-overlay/target/release/pubg-overlay.exe`.

Requirements: [Rust stable](https://rustup.rs); on Linux also the WebKitGTK dev packages (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`).

## Pull requests

- Describe what changed and why.
- Reference any related issue.
- Update `CHANGELOG.md` under `[Unreleased]` if your change is user-facing.

## Reporting bugs

Please open an issue with:
- Windows version
- Steps to reproduce
- Expected vs. actual behavior
- Screenshots if relevant (overlay/UI issues)
