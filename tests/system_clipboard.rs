use clipboard_rs::{Clipboard, ClipboardContext, ContentFormat};
#[cfg(not(target_os = "linux"))]
use std::io::Write;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

// CI runs these tests separately, with exclusive use of its clipboard.
#[test]
#[ignore = "uses and changes the system clipboard"]
fn paste_reads_system_clipboard() {
    let clipboard = ClipboardContext::new().unwrap();
    clipboard.set_text("copy and paste\n".into()).unwrap();
    let output = Command::new(binary()).arg("paste").output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"copy and paste\n");
}

// On X11, the owner process must remain alive; peebee copy currently exits.
#[cfg(not(target_os = "linux"))]
#[test]
#[ignore = "uses and changes the system clipboard"]
fn copy_persists_in_system_clipboard() {
    copy("copy and paste\n");
    let output = Command::new(binary()).arg("paste").output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"copy and paste\n");
}

#[test]
#[ignore = "uses and changes the system clipboard"]
fn wait_handles_text_and_nontext() {
    let clipboard = ClipboardContext::new().unwrap();
    for (flags, nontext, expected) in [
        (&[][..], false, &b"changed"[..]),
        (&["--silent"][..], false, &b""[..]),
        (&["--any"][..], false, &b"changed"[..]),
        (&["--any"][..], true, &b""[..]),
        (&["--any", "--silent"][..], true, &b""[..]),
    ] {
        clipboard.set_text("initial".into()).unwrap();
        let mut command = Command::new(binary());
        command.arg("wait").args(flags);
        let child = start(&mut command);
        if nontext {
            set_nontext(&clipboard);
        } else {
            clipboard.set_text("changed".into()).unwrap();
        }
        assert_eq!(finish(child), expected, "wait {flags:?}");
    }

    clipboard.set_text("same".into()).unwrap();
    let child = start(Command::new(binary()).args(["wait", "--any"]));
    clipboard.set_text("same".into()).unwrap();
    assert_eq!(finish(child), b"same");

    clipboard.set_text("initial".into()).unwrap();
    let mut child = start(Command::new(binary()).arg("wait"));
    set_nontext(&clipboard);
    std::thread::sleep(Duration::from_millis(250));
    assert!(child.0.try_wait().unwrap().is_none());
    clipboard.set_text("changed".into()).unwrap();
    assert_eq!(finish(child), b"changed");
}

#[test]
#[ignore = "uses and changes the system clipboard"]
fn capture_next_handles_text_and_nontext() {
    let clipboard = ClipboardContext::new().unwrap();
    set_nontext(&clipboard);
    let child = start(Command::new(binary()).args(["capture", "next"]));
    clipboard.set_text("next".into()).unwrap();
    assert_eq!(finish(child), b"next");
}

#[test]
#[ignore = "uses and changes the system clipboard"]
fn watch_handles_text_and_nontext() {
    let clipboard = ClipboardContext::new().unwrap();
    clipboard.set_text("initial".into()).unwrap();
    let mut child = start(Command::new(binary()).args(["capture", "next"]));
    set_nontext(&clipboard);
    std::thread::sleep(Duration::from_millis(250));
    assert!(child.0.try_wait().unwrap().is_none());
    clipboard.set_text("next".into()).unwrap();
    assert_eq!(finish(child), b"next");

    clipboard.set_text("initial".into()).unwrap();
    let mut child = start(Command::new(binary()).args(["watch", "--separator", "|"]));
    let mut stdout = child.0.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut first = [0; 3];
        stdout.read_exact(&mut first).unwrap();
        sender.send(first.to_vec()).unwrap();
        let mut second = [0; 4];
        stdout.read_exact(&mut second).unwrap();
        sender.send(second.to_vec()).unwrap();
    });
    clipboard.set_text("one".into()).unwrap();
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        b"one"
    );
    set_nontext(&clipboard);
    std::thread::sleep(Duration::from_millis(250));
    assert!(child.0.try_wait().unwrap().is_none());
    clipboard.set_text("two".into()).unwrap();
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        b"|two"
    );
    reader.join().unwrap();
}

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_peebee")
}

#[cfg(not(target_os = "linux"))]
fn copy(text: &str) {
    let mut child = Command::new(binary())
        .arg("copy")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

fn set_nontext(clipboard: &ClipboardContext) {
    clipboard.set_html("<b>non-text</b>".into()).unwrap();
    assert!(!clipboard.has(ContentFormat::Text));
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(command: &mut Command) -> Running {
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // This is a startup assumption, not a readiness signal.
    std::thread::sleep(Duration::from_millis(200));
    Running(child)
}

fn finish(mut child: Running) -> Vec<u8> {
    let (sender, receiver) = mpsc::channel();
    let mut stdout = child.0.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut output = Vec::new();
        let result = stdout.read_to_end(&mut output).map(|_| output);
        let _ = sender.send(result);
    });
    let output = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("command did not exit")
        .unwrap();
    assert!(child.0.wait().unwrap().success());
    reader.join().unwrap();
    output
}
