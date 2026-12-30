# Peebee :clipboard:

[![Crates.io version](https://img.shields.io/crates/v/peebee)](https://crates.io/crates/peebee)
[![CI](https://github.com/omni-tools/peebee/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/omni-tools/peebee/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE.md)

```
⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣀⢀⢀⠀⡀⠀⠀⠀⠀⠀⠀⠀
⠀⠀⠀⠀⠀⠀⠀⠀⠀⢀⡤⣿⣬⣿⣿⣷⣾⣆⠀⠀⠀⠀⠀⠀
⠀⠀⠀⠀⠀⠀⠀⠀⠀⣸⣟⣻⣿⣿⣿⣿⣿⣿⡄⠀⠀⠀⠀⠀       ███████                  ██
⠀⠀⠀⠀⠀⠀⠀⠀⠀⠻⣿⣿⣤⣐⣖⣠⣥⣂⡀⠀⠀⠀⠀⠀      ░██░░░░██                ░██
⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠸⣿⣿⣿⣿⣿⣿⣿⠃⠀⠀⠀⠀⠀      ░██   ░██  █████   █████ ░██       █████   █████
⠀⠀⠀⠀⠀⠀⠀⠀⠀⡀⠀⢿⣿⠿⣿⣿⣿⠟⠀⠀⠀⠀⠀⠀      ░███████  ██░░░██ ██░░░██░██████  ██░░░██ ██░░░██
⠀⠀⠀⠀⠀⠀⠀⠀⠀⣷⡄⣿⠻⠷⠖⣩⡅⠀⠀⠀⠀⠀⠀⠀      ░██░░░░  ░███████░███████░██░░░██░███████░███████
⠀⠀⠀⠀⠀⠀⠀⢀⠀⣿⣿⣿⣤⣠⠾⣫⠆⢀⡀⠀⠀⠀⠀⠀      ░██      ░██░░░░ ░██░░░░ ░██  ░██░██░░░░ ░██░░░░
⠀⠀⠀⠀⢠⠖⣠⡾⣯⡄⡘⠛⣿⣿⣿⣅⢸⣿⣷⣧⡠⣀⡆⠀      ░██      ░░██████░░██████░██████ ░░██████░░██████
⠀⠀⠀⠀⣿⠫⠽⢃⢿⣿⣴⣶⠟⢻⠏⠉⢛⡅⢻⣿⣷⡜⠯⠁      ░░        ░░░░░░  ░░░░░░ ░░░░░    ░░░░░░  ░░░░░░
⠀⠀⠀⠀⠋⠐⠰⠆⠘⠈⡿⠋⣠⣶⡗⢂⣘⡃⠀⠀⣭⣶⠀⠀
⠀⠀⠀⠀⢸⠀⣴⠆⠠⠎⢠⡘⢢⡉⠀⠀⠁⠁⠀⠀⣙⡱⠶⢀
```
<!-- src/banner.txt -->

***Peebee*** - aka *PB* - is a small clipboard companion for your terminal, scripts or coding agents.
It copies, pastes, watches, and captures plain text on macOS, with broader platform support planned.

## Install

With [Rust and Cargo](https://www.rust-lang.org/tools/install) 1.86 or newer installed:

```sh
cargo install peebee
```

## Use

```sh
echo "Hello, clipboard!" | peebee copy
peebee paste
peebee capture next  # Wait for the next changed clipboard value
```

**Available subcommands:**
- `copy`: copy standard input to the clipboard.
- `paste`: write clipboard text to standard output.
- `wait`: wait for a clipboard change _(`--any` to detect also non-text changes; `--silent` suppresses output)_.
- `watch`: stream clipboard text changes _(`--separator` sets the text between values)_.
- `capture`: collect clipboard changes until Ctrl-C _(`--separator` separates values; `--output` writes to a file; `--overwrite` replaces it)_.
- `capture next`: collect the next changed text value and exit (`--output FILE [--overwrite]`).
- `help`: show command help.


`peebee wait`, `peebee watch`, and `peebee capture` ignore clipboard contents without a text representation.
`peebee wait --any` (or `-a`) also detects non-text changes.

To collect changes in a file, run:
```sh
peebee capture --output clips.txt
```
This will stack all clipboard text content that gets copied during execution.
Press <kbd>Ctrl-C</kbd> to stop and save the captured values.
Existing files are protected unless you also pass `--overwrite`.

Run `peebee --help` for available commands.
Run `peebee watch --help` or similar to see subcommand options.

<!-- CHORE: Refresh with `target/debug/peebee --help ` -->
```
Copy and paste plain text through the system clipboard

Usage: peebee [COMMAND]

Commands:
  copy     Copy standard input to the clipboard
  paste    Write clipboard text to standard output
  wait     Wait for the clipboard to change
  watch    Stream clipboard text changes
  capture  Collect clipboard changes until Ctrl-C
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

For bug reports or feature requests, use [GitHub Issues](https://github.com/omni-tools/peebee/issues).


## History
This program combines ideas from several macOS clipboard utils I've been
drafting in my personal config over the last few years.
I first intended to call it `pb`, but it sounds like _Peebee_, which reminded me
of a [Mass Effect character](https://masseffect.fandom.com/wiki/Pelessaria_B%27Sayle), so I settled on that name.
(Which fits perfectly in the omni-tools orga :wink:)
<!-- hence (upcoming) banner -->

## Developing and contributing

Fork or clone the repository and, with Rust installed, run:

```sh
cargo build
cargo test
cargo fmt --check
cargo clippy -- -D warnings
```

The development executable is available at `target/debug/peebee`.

The system clipboard tests are ignored by default because they replace the
clipboard contents. Run them one at a time with:

```sh
cargo test --test system_clipboard -- --ignored --test-threads=1
```
On Linux, run that command in an X11 session, or prefix it with `xvfb-run -a`.
