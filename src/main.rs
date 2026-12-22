use clap::{Parser, Subcommand};
use clipboard_rs::{Clipboard, ClipboardContext};
use std::io::{self, Read, Write};
mod changes;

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
    /// Wait for the clipboard text to change
    Wait {
        /// Do not print the changed value
        #[arg(long)]
        silent: bool,
    },
    /// Stream clipboard text changes
    Watch {
        /// Text placed between values
        #[arg(long, default_value = "\n\n")]
        separator: String,
    },
}

fn watch_changes<R, E>(
    changes: &mut changes::Changes<R>,
    mut pause: impl FnMut(),
    mut output: impl Write,
    separator: &str,
) -> Result<(), E>
where
    R: FnMut() -> Result<String, E>,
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

fn run(command: Option<Command>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match command {
        None => Ok(()),
        Some(Command::Copy) => {
            let mut text = String::new();
            io::stdin().read_to_string(&mut text)?;
            ClipboardContext::new()?.set_text(text)?;
            Ok(())
        }
        Some(Command::Paste) => {
            let text = ClipboardContext::new()?.get_text()?;
            io::stdout().write_all(text.as_bytes())?;
            Ok(())
        }
        Some(Command::Wait { silent }) => {
            let clipboard = ClipboardContext::new()?;
            let mut changes = changes::Changes::new(|| clipboard.get_text())?;
            if let Some(value) = changes.next(poll_delay, || false)? {
                if !silent {
                    io::stdout().write_all(value.as_bytes())?;
                }
            }
            Ok(())
        }
        Some(Command::Watch { separator }) => {
            let clipboard = ClipboardContext::new()?;
            let mut changes = changes::Changes::new(|| clipboard.get_text())?;
            watch_changes(&mut changes, poll_delay, io::stdout(), &separator)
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

    #[test]
    fn watch_streams_changes_with_separator_and_skips_duplicates() {
        let mut values = ["initial", "initial", "one", "one", "", "two"].into_iter();
        let mut changes = changes::Changes::new(|| {
            values
                .next()
                .map(str::to_owned)
                .ok_or_else(|| io::Error::other("end"))
        })
        .unwrap();
        let mut output = Vec::new();
        let result = watch_changes(&mut changes, || {}, &mut output, "|");
        assert!(result.is_err());
        assert_eq!(output, b"one||two");
    }
}
