# Change Log

All notable changes to Peebee will be documented in this file.
This project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-30

### Added

- Copy and paste plain text from the command line.
- Wait for a clipboard change or watch changes as they happen.
- Capture changes until Ctrl-C, or capture the next changed value.
- Write captured values to a file, with explicit overwrite protection.
- Wait for a clipboard change with `wait --any` (`-a`), and use
  `-s` as a short form of `--silent`.
- On macOS, `paste` outputs nothing when the clipboard has no text; text-only
  `wait`, `watch`, and `capture` skip clipboard values without text.

[unreleased]: https://github.com/omni-tools/peebee/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/omni-tools/peebee/releases/tag/v0.1.0
