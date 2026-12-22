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
