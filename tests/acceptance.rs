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
        self.replace_clipboard_bytes(value.as_bytes());
    }

    fn replace_clipboard_bytes(&self, value: &[u8]) {
        let temporary = self.0.join("next");
        fs::write(&temporary, value).unwrap();
        fs::rename(temporary, self.0.join("clipboard")).unwrap();
    }
}

#[test]
fn wait_handles_text_and_unsupported_content_for_each_option() {
    type WaitCase<'a> = (&'a str, &'a [&'a str], &'a [u8], &'a [u8], &'a [u8]);
    let cases: &[WaitCase<'_>] = &[
        ("default", &[], &[0xff], b"next", b"next"),
        ("silent", &["-s"], &[0xff], b"next", b""),
        ("any", &["-a"], b"initial", &[0xff], b""),
        ("any-silent", &["-as"], b"initial", &[0xff], b""),
        ("any-text", &["--any"], b"initial", b"next", b"next"),
    ];
    for (name, flags, initial, next, expected) in cases {
        let sandbox = Sandbox::new(name);
        fs::write(sandbox.0.join("clipboard"), initial).unwrap();
        let ready = sandbox.0.join("ready");
        let mut child = Running(
            sandbox
                .command()
                .arg("wait")
                .args(*flags)
                .env("PEEBEE_TEST_READY", &ready)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        wait_until_ready(&mut child.0, &ready);
        sandbox.replace_clipboard_bytes(next);
        let deadline = Instant::now() + Duration::from_secs(10);
        while child.0.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "wait {name} did not exit");
            std::thread::yield_now();
        }
        let mut output = Vec::new();
        std::io::Read::read_to_end(&mut child.0.stdout.take().unwrap(), &mut output).unwrap();
        assert!(child.0.wait().unwrap().success(), "wait {name} failed");
        assert_eq!(&output, expected, "wait {name} output");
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

#[test]
fn capture_next_waits_when_initial_clipboard_has_no_text() {
    let sandbox = Sandbox::new("capture-next-nontext");
    fs::write(sandbox.0.join("clipboard"), [0xff]).unwrap();
    let ready = sandbox.0.join("ready");
    let mut child = Running(
        sandbox
            .command()
            .args(["capture", "next"])
            .env("PEEBEE_TEST_READY", &ready)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until_ready(&mut child.0, &ready);
    sandbox.replace_clipboard("next text");
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "capture next did not exit");
        std::thread::yield_now();
    }
    let mut output = String::new();
    std::io::Read::read_to_string(&mut child.0.stdout.take().unwrap(), &mut output).unwrap();
    assert!(child.0.wait().unwrap().success());
    assert_eq!(output, "next text");
}

#[test]
fn capture_next_skips_nontext_after_starting() {
    let sandbox = Sandbox::new("capture-next-intervening-nontext");
    fs::write(sandbox.0.join("clipboard"), "initial").unwrap();
    let ready = sandbox.0.join("ready");
    let mut child = Running(
        sandbox
            .command()
            .args(["capture", "next"])
            .env("PEEBEE_TEST_READY", &ready)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until_ready(&mut child.0, &ready);
    sandbox.replace_clipboard_bytes(&[0xff]);
    let deadline = Instant::now() + Duration::from_secs(10);
    while fs::read(&ready).unwrap_or_default() != b"nontext" {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "capture exited on non-text"
        );
        assert!(Instant::now() < deadline, "capture did not read non-text");
        std::thread::yield_now();
    }
    sandbox.replace_clipboard("next text");
    while child.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "capture did not exit on text");
        std::thread::yield_now();
    }
    let mut output = String::new();
    std::io::Read::read_to_string(&mut child.0.stdout.take().unwrap(), &mut output).unwrap();
    assert!(child.0.wait().unwrap().success());
    assert_eq!(output, "next text");
}

#[test]
fn watch_skips_nontext_at_start_and_between_text_changes() {
    let sandbox = Sandbox::new("watch-nontext");
    fs::write(sandbox.0.join("clipboard"), [0xff]).unwrap();
    let ready = sandbox.0.join("ready");
    let mut child = Running(
        sandbox
            .command()
            .args(["watch", "--separator", "|"])
            .env("PEEBEE_TEST_READY", &ready)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_until_ready(&mut child.0, &ready);
    let mut stdout = child.0.stdout.take().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut first = [0; 3];
        stdout.read_exact(&mut first).unwrap();
        sender.send(first.to_vec()).unwrap();
        let mut second = [0; 4];
        stdout.read_exact(&mut second).unwrap();
        sender.send(second.to_vec()).unwrap();
    });
    sandbox.replace_clipboard("one");
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        b"one"
    );
    sandbox.replace_clipboard_bytes(&[0xff]);
    let deadline = Instant::now() + Duration::from_secs(10);
    while fs::read(&ready).unwrap_or_default() != b"nontext" {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "watch exited on non-text"
        );
        assert!(Instant::now() < deadline, "watch did not read non-text");
        std::thread::yield_now();
    }
    sandbox.replace_clipboard("two");
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        b"|two"
    );
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "watch exited unexpectedly"
    );
    reader.join().unwrap();
}
