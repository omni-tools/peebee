# Peebee

Peebee is a work-in-progress command-line tool for plain-text clipboard operations on macOS.

## Build and verify

Install the Rust toolchain, then run:

```sh
cargo build
cargo test
cargo fmt --check
cargo clippy -- -D warnings
```

The executable is available at `target/debug/peebee`.
The current executable is a scaffold; clipboard commands are not implemented yet.
