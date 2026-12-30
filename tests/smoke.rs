use std::io::Write;
use std::process::{Command, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_peebee")
}

#[test]
fn peebee_starts_successfully() {
    assert!(Command::new(binary()).status().unwrap().success());
}

#[test]
#[ignore = "uses and changes the system clipboard"]
fn copy_reads_stdin_and_paste_writes_clipboard_text() {
    let mut child = Command::new(binary())
        .arg("copy")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"peebee integration\n")
        .unwrap();
    assert!(child.wait().unwrap().success());

    let output = Command::new(binary()).arg("paste").output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"peebee integration\n");
}

#[test]
fn unknown_command_fails_with_helpful_error() {
    let output = Command::new(binary()).arg("unknown").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown"));
}

#[test]
fn help_lists_copy_and_paste() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("copy"));
    assert!(help.contains("paste"));
}

#[test]
fn help_shows_the_description_after_the_readme_banner() {
    let readme = include_str!("../README.md");
    let banner = readme.split("```\n").nth(1).unwrap().trim_end();
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    let description = help
        .find("Copy and paste plain text through the system clipboard")
        .unwrap();
    let art = help
        .find(banner)
        .expect("help should show the README banner");
    let usage = help.find("Usage:").unwrap();
    assert!(art < description && description < usage);
}

#[test]
fn copy_rejects_non_utf8_stdin() {
    let mut child = Command::new(binary())
        .arg("copy")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&[0xff]).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("stream did not contain valid UTF-8"));
}

#[test]
fn wait_help_exposes_silent_option() {
    let output = Command::new(binary())
        .args(["wait", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("--silent"));
}

#[test]
fn watch_help_exposes_separator_option() {
    let output = Command::new(binary())
        .args(["watch", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("--separator"));
}

#[test]
fn capture_rejects_overwrite_without_output() {
    let output = Command::new(binary())
        .args(["capture", "--overwrite"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--output"));
}

#[test]
fn capture_next_help_offers_output_options() {
    let output = Command::new(binary())
        .args(["capture", "next", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("--output"));
    assert!(help.contains("--overwrite"));
}

#[test]
fn capture_next_refuses_existing_file_before_accessing_clipboard() {
    let path = std::env::temp_dir().join(format!("peebee-next-existing-{}", std::process::id()));
    std::fs::write(&path, "original").unwrap();
    let output = Command::new(binary())
        .args(["capture", "next", "--output"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("already exists"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
    std::fs::remove_file(path).unwrap();
}
