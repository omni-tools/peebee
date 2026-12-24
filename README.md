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
On macOS, pipe plain text into `peebee copy` to put it on the clipboard, or run
`peebee paste` to write the clipboard's text to standard output. The `pb` alias
can be used in the same way.

The clipboard round-trip test is ignored by default because it replaces the
system clipboard. To run it explicitly, use `cargo test -- --ignored`.

The cross-platform CLI acceptance tests use an isolated file-backed clipboard
instead of the system clipboard:

```sh
cargo test --features acceptance-testing
```

The `acceptance-testing` feature is for tests only. It enables the
`PEEBEE_TEST_CLIPBOARD` and `PEEBEE_TEST_READY` environment variables in the
executable; normal builds use the system clipboard.
