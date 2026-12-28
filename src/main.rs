use clap::{Parser, Subcommand};
use std::io::{self, Read, Write};
mod changes;
mod clipboard;
mod wait;
use clipboard::ClipboardAccess;

#[derive(Parser)]
#[command(
    name = "peebee",
    version,
    about = "Copy and paste plain text through the system clipboard"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Copy standard input to the clipboard
    Copy,
    /// Write clipboard text to standard output
    Paste,
    /// Wait for the clipboard to change
    Wait {
        /// Wait for any clipboard change
        #[arg(short, long)]
        any: bool,
        /// Do not print the changed value
        #[arg(short, long)]
        silent: bool,
    },
    /// Stream clipboard text changes
    Watch {
        /// Text placed between values
        #[arg(long, default_value = "\n\n")]
        separator: String,
    },
    /// Collect clipboard changes until Ctrl-C
    Capture {
        /// Text placed between values
        #[arg(long, default_value = "\n\n")]
        separator: String,
        /// Write the result to a file
        #[arg(long, global = true)]
        output: Option<std::path::PathBuf>,
        /// Replace an existing output file
        #[arg(long, global = true, requires = "output")]
        overwrite: bool,
        #[command(subcommand)]
        mode: Option<CaptureMode>,
    },
}

#[derive(Subcommand)]
enum CaptureMode {
    /// Capture the next changed clipboard value and exit
    Next,
}

fn capture_changes<R, E>(
    changes: &mut changes::Changes<R>,
    mut pause: impl FnMut(),
    mut stop: impl FnMut() -> bool,
    next_only: bool,
) -> Result<Vec<String>, E>
where
    R: FnMut() -> Result<Option<String>, E>,
{
    let mut values = Vec::new();
    while let Some(value) = changes.next(&mut pause, &mut stop)? {
        values.push(value);
        if next_only {
            break;
        }
    }
    Ok(values)
}

fn validate_capture_output(path: Option<&std::path::Path>, overwrite: bool) -> io::Result<()> {
    if let Some(path) = path {
        if !overwrite {
            match std::fs::symlink_metadata(path) {
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("output file already exists: {}", path.display()),
                    ))
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}

fn write_capture_file(path: &std::path::Path, value: &str, overwrite: bool) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    if overwrite {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    options.open(path)?.write_all(value.as_bytes())
}

fn watch_changes<R, E>(
    changes: &mut changes::Changes<R>,
    mut pause: impl FnMut(),
    mut output: impl Write,
    separator: &str,
) -> Result<(), E>
where
    R: FnMut() -> Result<Option<String>, E>,
    E: From<io::Error>,
{
    let mut first = true;
    while let Some(value) = changes.next(&mut pause, || false)? {
        if !first {
            output.write_all(separator.as_bytes())?;
        }
        output.write_all(value.as_bytes())?;
        output.flush()?;
        first = false;
    }
    Ok(())
}

fn paste_text(
    result: Result<String, Box<dyn std::error::Error + Send + Sync>>,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    match result {
        // clipboard-rs reports this when the macOS pasteboard has no string.
        Err(error) if cfg!(target_os = "macos") && error.to_string() == "No string found" => {
            Ok(String::new())
        }
        other => other,
    }
}

fn run(command: Option<Command>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match command {
        None => Ok(()),
        Some(Command::Copy) => {
            let mut text = String::new();
            io::stdin().read_to_string(&mut text)?;
            ClipboardAccess::new()?.set_text(text)?;
            Ok(())
        }
        Some(Command::Paste) => {
            let text = paste_text(ClipboardAccess::new()?.get_text())?;
            io::stdout().write_all(text.as_bytes())?;
            Ok(())
        }
        Some(Command::Wait { any, silent }) => {
            let clipboard = ClipboardAccess::new()?;
            let value = if any {
                clipboard.wait_any(silent)?
            } else {
                let mut changes = changes::Changes::new(|| {
                    clipboard.wait_snapshot(true).map(|snapshot| snapshot.text)
                })?;
                changes.next(poll_delay, || false)?
            };
            if let Some(value) = value {
                if !silent {
                    io::stdout().write_all(value.as_bytes())?;
                }
            }
            Ok(())
        }
        Some(Command::Watch { separator }) => {
            let clipboard = ClipboardAccess::new()?;
            let mut changes = changes::Changes::new(|| {
                clipboard.wait_snapshot(true).map(|snapshot| snapshot.text)
            })?;
            watch_changes(&mut changes, poll_delay, io::stdout(), &separator)
        }
        Some(Command::Capture {
            separator,
            output,
            overwrite,
            mode,
        }) => {
            use std::sync::{
                atomic::{AtomicBool, Ordering},
                Arc,
            };
            validate_capture_output(output.as_deref(), overwrite)?;
            let interrupted = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted))?;
            let clipboard = ClipboardAccess::new()?;
            let mut changes = changes::Changes::new(|| {
                clipboard.wait_snapshot(true).map(|snapshot| snapshot.text)
            })?;
            let values = capture_changes(
                &mut changes,
                poll_delay,
                || interrupted.load(Ordering::Relaxed),
                matches!(mode, Some(CaptureMode::Next)),
            )?;
            let result = values.join(&separator);
            if let Some(path) = output {
                write_capture_file(&path, &result, overwrite)?;
            } else {
                io::stdout().write_all(result.as_bytes())?;
            }
            Ok(())
        }
    }
}

fn poll_delay() {
    std::thread::sleep(std::time::Duration::from_millis(100));
}

fn main() {
    if let Err(error) = run(Cli::parse().command) {
        eprintln!("peebee: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn paste_treats_missing_text_as_empty_but_preserves_other_errors() {
        let no_text: Result<String, Box<dyn std::error::Error + Send + Sync>> =
            Err("No string found".into());
        assert_eq!(paste_text(no_text).unwrap(), "");

        let unavailable: Result<String, Box<dyn std::error::Error + Send + Sync>> =
            Err("NSPasteboard#pasteboardItems errored".into());
        assert!(paste_text(unavailable).is_err());
    }

    #[test]
    fn capture_next_stops_after_first_changed_value() {
        let mut values = ["initial", "initial", "next", "later"].into_iter();
        let mut changes =
            changes::Changes::new(|| Ok::<_, io::Error>(Some(values.next().unwrap().to_string())))
                .unwrap();
        let result = capture_changes(&mut changes, || {}, || false, true).unwrap();
        assert_eq!(result, ["next"]);
        assert_eq!(changes.next(|| {}, || false).unwrap(), Some("later".into()));
    }

    #[test]
    fn capture_next_skips_nontext_and_repeated_values() {
        let mut values = [Some("initial"), None, Some("initial"), Some("next")].into_iter();
        let mut changes =
            changes::Changes::new(|| Ok::<_, io::Error>(values.next().unwrap().map(str::to_owned)))
                .unwrap();
        assert_eq!(
            capture_changes(&mut changes, || {}, || false, true).unwrap(),
            ["next"]
        );
    }

    #[test]
    fn capture_keeps_values_across_nontext_entries() {
        use std::cell::Cell;
        let reads = Cell::new(0);
        let mut values = [Some("initial"), Some("one"), None, Some("two")].into_iter();
        let mut changes = changes::Changes::new(|| {
            reads.set(reads.get() + 1);
            Ok::<_, io::Error>(values.next().unwrap().map(str::to_owned))
        })
        .unwrap();
        let captured = capture_changes(&mut changes, || {}, || reads.get() >= 4, false).unwrap();
        assert_eq!(captured, ["one", "two"]);
    }

    #[test]
    fn watch_streams_changes_with_separator_and_skips_duplicates() {
        let mut values = ["initial", "initial", "one", "one", "", "two"].into_iter();
        let mut changes = changes::Changes::new(|| {
            values
                .next()
                .map(|value| Some(value.to_owned()))
                .ok_or_else(|| io::Error::other("end"))
        })
        .unwrap();
        let mut output = Vec::new();
        let result = watch_changes(&mut changes, || {}, &mut output, "|");
        assert!(result.is_err());
        assert_eq!(output, b"one||two");
    }

    #[test]
    fn capture_collects_changes_until_stopped() {
        use std::cell::Cell;
        let mut values = ["initial", "one", "one", "", "two"].into_iter();
        let mut changes =
            changes::Changes::new(|| Ok::<_, io::Error>(Some(values.next().unwrap().to_string())))
                .unwrap();
        let calls = Cell::new(0);
        let collected = capture_changes(
            &mut changes,
            || {},
            || {
                calls.set(calls.get() + 1);
                calls.get() > 8
            },
            false,
        )
        .unwrap();
        assert_eq!(collected, ["one", "", "two"]);
    }

    #[test]
    fn capture_file_refuses_existing_unless_overwrite_requested() {
        let path = std::env::temp_dir().join(format!("peebee-capture-{}", std::process::id()));
        std::fs::write(&path, "original").unwrap();
        assert!(write_capture_file(&path, "new", false).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
        write_capture_file(&path, "new", true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        std::fs::remove_file(path).unwrap();
    }
}
