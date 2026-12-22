use clap::{Parser, Subcommand};
use clipboard_rs::{Clipboard, ClipboardContext};
use std::io::{self, Read, Write};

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
    /// Collect clipboard changes until Ctrl-C
    Capture {
        #[arg(long, default_value = "\n\n")]
        separator: String,
        #[arg(long)]
        output: Option<std::path::PathBuf>,
        #[arg(long, requires = "output")]
        overwrite: bool,
    },
    /// Stream clipboard text changes
    Watch {
        /// Text placed between values
        #[arg(long, default_value = "\n\n")]
        separator: String,
    },
    /// Wait for the clipboard text to change
    Wait {
        /// Do not print the changed value
        #[arg(long)]
        silent: bool,
    },
}

fn wait_for_change<E>(
    mut read: impl FnMut() -> Result<String, E>,
    mut pause: impl FnMut(),
) -> Result<String, E> {
    let previous = read()?;
    loop {
        pause();
        let current = read()?;
        if current != previous {
            return Ok(current);
        }
    }
}

fn watch_changes<E: From<io::Error>>(
    mut read: impl FnMut() -> Result<String, E>,
    mut pause: impl FnMut(),
    mut output: impl Write,
    separator: &str,
) -> Result<(), E> {
    let mut previous = read()?;
    let mut first = true;
    loop {
        pause();
        let current = read()?;
        if current != previous {
            if !first {
                output.write_all(separator.as_bytes())?;
            }
            output.write_all(current.as_bytes())?;
            output.flush()?;
            first = false;
            previous = current;
        }
    }
}

fn capture_changes<E>(
    mut read: impl FnMut() -> Result<String, E>,
    mut pause: impl FnMut(),
    mut interrupted: impl FnMut() -> bool,
) -> Result<Vec<String>, E> {
    let mut previous = read()?;
    let mut values = Vec::new();
    while !interrupted() {
        pause();
        if interrupted() {
            break;
        }
        let current = read()?;
        if current != previous {
            values.push(current.clone());
            previous = current;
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

fn write_wait_result(mut output: impl Write, value: &str, silent: bool) -> io::Result<()> {
    if !silent {
        output.write_all(value.as_bytes())?;
    }
    Ok(())
}

fn run(command: Option<Command>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match command {
        None => Ok(()),
        Some(Command::Copy) => {
            let mut text = String::new();
            io::stdin().read_to_string(&mut text)?;
            ClipboardContext::new()?.set_text(text)?;
            Ok(())
        }
        Some(Command::Capture {
            separator,
            output,
            overwrite,
        }) => {
            validate_capture_output(output.as_deref(), overwrite)?;
            use std::sync::{
                atomic::{AtomicBool, Ordering},
                Arc,
            };
            let interrupted = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted))?;
            let clipboard = ClipboardContext::new()?;
            let values = capture_changes(
                || clipboard.get_text(),
                || std::thread::sleep(std::time::Duration::from_millis(100)),
                || interrupted.load(Ordering::Relaxed),
            )?;
            let result = values.join(&separator);
            if let Some(path) = output {
                write_capture_file(&path, &result, overwrite)?;
            } else {
                io::stdout().write_all(result.as_bytes())?;
            }
            Ok(())
        }
        Some(Command::Watch { separator }) => {
            let clipboard = ClipboardContext::new()?;
            watch_changes(
                || clipboard.get_text(),
                || std::thread::sleep(std::time::Duration::from_millis(100)),
                io::stdout(),
                &separator,
            )
        }
        Some(Command::Wait { silent }) => {
            let clipboard = ClipboardContext::new()?;
            let text = wait_for_change(
                || clipboard.get_text(),
                || std::thread::sleep(std::time::Duration::from_millis(100)),
            )?;
            write_wait_result(io::stdout(), &text, silent)?;
            Ok(())
        }
        Some(Command::Paste) => {
            let text = ClipboardContext::new()?.get_text()?;
            io::stdout().write_all(text.as_bytes())?;
            Ok(())
        }
    }
}

fn main() {
    if let Err(error) = run(Cli::parse().command) {
        eprintln!("peebee: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod wait_tests {
    use super::*;

    #[test]
    fn detects_changed_and_empty_values() {
        let mut values = ["same", "same", ""].into_iter();
        let result = wait_for_change(
            || Ok::<_, io::Error>(values.next().unwrap().to_string()),
            || {},
        );
        assert_eq!(result.unwrap(), "");
    }

    #[test]
    fn silent_wait_suppresses_output() {
        let mut output = Vec::new();
        write_wait_result(&mut output, "value", true).unwrap();
        assert!(output.is_empty());
        write_wait_result(&mut output, "value", false).unwrap();
        assert_eq!(output, b"value");
    }
}

#[cfg(test)]
mod watch_tests {
    use super::*;

    #[test]
    fn streams_changes_with_separator_and_skips_duplicates() {
        let mut values = ["initial", "initial", "one", "one", "", "two"].into_iter();
        let mut output = Vec::new();
        let result = watch_changes(
            || {
                values
                    .next()
                    .map(str::to_owned)
                    .ok_or(io::Error::other("end"))
            },
            || {},
            &mut output,
            "|",
        );
        assert!(result.is_err());
        assert_eq!(output, b"one||two");
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn refuses_existing_output_without_overwrite() {
        let path = std::env::temp_dir().join(format!("peebee-capture-{}", std::process::id()));
        std::fs::write(&path, "original").unwrap();
        assert!(validate_capture_output(Some(&path), false).is_err());
        assert!(validate_capture_output(Some(&path), true).is_ok());
        assert!(write_capture_file(&path, "new", false).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
        write_capture_file(&path, "new", true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn collects_changes_until_interrupted() {
        let mut values = ["start", "one", "one", "", "two"].into_iter();
        let mut polls = 0;
        let result = capture_changes(
            || {
                values
                    .next()
                    .map(str::to_owned)
                    .ok_or(io::Error::other("end"))
            },
            || {},
            || {
                polls += 1;
                polls > 8
            },
        )
        .unwrap();
        assert_eq!(result, ["one", "", "two"]);
    }
}
