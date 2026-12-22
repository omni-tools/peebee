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

## Shell integration

Source `shell/peebee.zsh` from your zsh startup file to enable `pb load` in the
current shell. For example, add this to `~/.zshrc`:

```zsh
source /path/to/peebee/shell/peebee.zsh
```

The `pb` function sends all other arguments to the `peebee` executable. Set
`PEEBEE_BIN` to its path if it is not available as `peebee` on `PATH`.
`pb load` evaluates the current clipboard text in the calling shell.
