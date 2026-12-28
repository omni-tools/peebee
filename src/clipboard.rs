use crate::wait::Snapshot;
use clipboard_rs::{
    Clipboard, ClipboardContext, ClipboardHandler, ClipboardWatcher, ClipboardWatcherContext,
    ContentFormat,
};
use std::error::Error;
use std::sync::mpsc;
use std::time::Duration;

type ClipboardError = Box<dyn Error + Send + Sync>;

struct ChangeNotifier(mpsc::Sender<()>);

impl ClipboardHandler for ChangeNotifier {
    fn on_clipboard_change(&mut self) {
        let _ = self.0.send(());
    }
}

pub enum ClipboardAccess {
    System(ClipboardContext),
    #[cfg(feature = "acceptance-testing")]
    TestFile(std::path::PathBuf),
}

impl ClipboardAccess {
    pub fn new() -> Result<Self, ClipboardError> {
        #[cfg(feature = "acceptance-testing")]
        if let Some(path) = std::env::var_os("PEEBEE_TEST_CLIPBOARD") {
            return Ok(Self::TestFile(path.into()));
        }
        Ok(Self::System(ClipboardContext::new()?))
    }

    pub fn get_text(&self) -> Result<String, ClipboardError> {
        match self {
            Self::System(clipboard) => clipboard.get_text(),
            #[cfg(feature = "acceptance-testing")]
            Self::TestFile(path) => {
                let text = std::fs::read_to_string(path)?;
                if let Some(ready) = std::env::var_os("PEEBEE_TEST_READY") {
                    std::fs::write(ready, b"ready")?;
                }
                Ok(text)
            }
        }
    }

    pub fn wait_snapshot(&self, include_text: bool) -> Result<Snapshot, ClipboardError> {
        match self {
            Self::System(clipboard) => {
                let text = if include_text {
                    optional_text(clipboard)?
                } else {
                    None
                };
                #[cfg(feature = "acceptance-testing")]
                if let Some(ready) = std::env::var_os("PEEBEE_TEST_READY") {
                    std::fs::write(ready, if text.is_some() { "text" } else { "nontext" })?;
                }
                Ok(Snapshot {
                    #[cfg(any(test, feature = "acceptance-testing"))]
                    revision: Vec::new(),
                    text,
                })
            }
            #[cfg(feature = "acceptance-testing")]
            Self::TestFile(path) => {
                let bytes = std::fs::read(path)?;
                let text = if include_text {
                    String::from_utf8(bytes.clone()).ok()
                } else {
                    None
                };
                if let Some(ready) = std::env::var_os("PEEBEE_TEST_READY") {
                    std::fs::write(ready, if text.is_some() { "text" } else { "nontext" })?;
                }
                Ok(Snapshot {
                    revision: bytes,
                    text,
                })
            }
        }
    }

    pub fn wait_any(&self, silent: bool) -> Result<Option<String>, ClipboardError> {
        match self {
            Self::System(clipboard) => {
                let (sender, receiver) = mpsc::channel();
                let mut watcher =
                    ClipboardWatcherContext::new_with_interval(Duration::from_millis(100))?;
                watcher.add_handler(ChangeNotifier(sender));
                let shutdown = watcher.get_shutdown_channel();
                #[cfg(feature = "acceptance-testing")]
                let ready = std::env::var_os("PEEBEE_TEST_READY");
                let worker = std::thread::spawn(move || {
                    #[cfg(feature = "acceptance-testing")]
                    if let Some(ready) = ready {
                        let _ = std::fs::write(ready, if silent { "nontext" } else { "text" });
                    }
                    watcher.start_watch();
                });
                let changed = receiver.recv();
                shutdown.stop();
                worker.join().map_err(|_| "clipboard watcher panicked")?;
                changed.map_err(|_| "clipboard watcher stopped before a change")?;
                if silent {
                    Ok(None)
                } else {
                    optional_text(clipboard)
                }
            }
            #[cfg(feature = "acceptance-testing")]
            Self::TestFile(_) => crate::wait::wait_for_change(
                || self.wait_snapshot(!silent),
                || std::thread::sleep(Duration::from_millis(100)),
                true,
            ),
        }
    }

    pub fn set_text(&self, text: String) -> Result<(), ClipboardError> {
        match self {
            Self::System(clipboard) => clipboard.set_text(text),
            #[cfg(feature = "acceptance-testing")]
            Self::TestFile(path) => Ok(std::fs::write(path, text)?),
        }
    }
}

fn optional_text(clipboard: &ClipboardContext) -> Result<Option<String>, ClipboardError> {
    match clipboard.get_text() {
        Ok(text) if text.is_empty() && !clipboard.has(ContentFormat::Text) => {
            clipboard.available_formats()?;
            Ok(None)
        }
        Ok(text) => Ok(Some(text)),
        Err(error) if cfg!(target_os = "macos") && error.to_string() == "No string found" => {
            Ok(None)
        }
        Err(error) => {
            clipboard.available_formats()?;
            if clipboard.has(ContentFormat::Text) {
                Err(error)
            } else {
                Ok(None)
            }
        }
    }
}
