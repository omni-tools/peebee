#![cfg(feature = "acceptance-testing")]

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("peebee-acceptance-{}-{name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_peebee"));
        command.env("PEEBEE_TEST_CLIPBOARD", self.0.join("clipboard"));
        command
    }

    fn replace_clipboard(&self, value: &str) {
        let temporary = self.0.join("next");
        fs::write(&temporary, value).unwrap();
        fs::rename(temporary, self.0.join("clipboard")).unwrap();
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_until_ready(child: &mut Child, ready: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready.exists() {
        assert!(
            child.try_wait().unwrap().is_none(),
            "command exited before reading clipboard"
        );
        assert!(
            Instant::now() < deadline,
            "command did not start monitoring clipboard"
        );
        std::thread::yield_now();
    }
}

#[test]
fn copy_then_paste_round_trips_text_through_the_cli() {
    let sandbox = Sandbox::new("copy-paste");
    let mut child = sandbox
        .command()
        .arg("copy")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"Hello, clipboard!\n")
        .unwrap();
    assert!(child.wait().unwrap().success());

    let output = sandbox.command().arg("paste").output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"Hello, clipboard!\n");
}

#[test]
fn capture_next_outputs_one_changed_value_and_exits() {
    let sandbox = Sandbox::new("capture-next");
    fs::write(sandbox.0.join("clipboard"), "initial").unwrap();
    let ready = sandbox.0.join("ready");
    let mut child = Running(
        sandbox
            .command()
            .args(["capture", "next"])
            .env("PEEBEE_TEST_READY", &ready)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until_ready(&mut child.0, &ready);
    sandbox.replace_clipboard("next value");

    let deadline = Instant::now() + Duration::from_secs(10);
    while child.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "capture next did not exit");
        std::thread::yield_now();
    }
    let mut output = String::new();
    std::io::Read::read_to_string(&mut child.0.stdout.take().unwrap(), &mut output).unwrap();
    assert!(child.0.wait().unwrap().success());
    assert_eq!(output, "next value");
}
