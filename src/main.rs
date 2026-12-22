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
    }
}

fn main() {
    if let Err(error) = run(Cli::parse().command) {
        eprintln!("peebee: {error}");
        std::process::exit(1);
    }
}
