# Change Log

All notable changes to Peebee will be documented in this file.
This project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Copy and paste plain text from the command line.
- Wait for a clipboard change or watch changes as they happen.
- Capture changes until Ctrl-C, or capture the next changed value.
- Write captured values to a file, with explicit overwrite protection.
- Wait for a clipboard change with `wait --any` (`-a`), and use
  `-s` as a short form of `--silent`.

### Changed

- On macOS, `paste` outputs nothing when the clipboard has no text; text-only
  `wait`, `watch`, and `capture` skip clipboard values without text instead of exiting with an error.

[unreleased]: https://github.com/omni-tools/peebee/commits/dev
