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
                    retry_empty_clipboard(
                        || {
                            if clipboard.available_formats()?.is_empty() {
                                Ok(ClipboardState::Empty)
                            } else {
                                optional_text(clipboard).map(ClipboardState::Present)
                            }
                        },
                        Duration::from_millis(30),
                    )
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

enum ClipboardState {
    Empty,
    Present(Option<String>),
}

fn retry_empty_clipboard<R, E>(mut read: R, delay: Duration) -> Result<Option<String>, E>
where
    R: FnMut() -> Result<ClipboardState, E>,
{
    for attempt in 0..=3 {
        if attempt > 0 {
            std::thread::sleep(delay);
        }
        if let ClipboardState::Present(value) = read()? {
            return Ok(value);
        }
    }
    Ok(None)
}

fn optional_text(clipboard: &ClipboardContext) -> Result<Option<String>, ClipboardError> {
    optional_text_with(
        || clipboard.get_text(),
        || clipboard.has(ContentFormat::Text),
        || clipboard.available_formats().map(|_| ()),
    )
}

fn optional_text_with(
    mut read: impl FnMut() -> Result<String, ClipboardError>,
    mut has_text: impl FnMut() -> bool,
    mut check_formats: impl FnMut() -> Result<(), ClipboardError>,
) -> Result<Option<String>, ClipboardError> {
    let result = match read() {
        Ok(text) if text.is_empty() => {
            if has_text() {
                read()
            } else {
                check_formats()?;
                return Ok(None);
            }
        }
        result => result,
    };

    match result {
        Ok(text) => Ok(Some(text)),
        Err(error) if cfg!(target_os = "macos") && error.to_string() == "No string found" => {
            Ok(None)
        }
        Err(error) => {
            check_formats()?;
            if has_text() {
                Err(error)
            } else {
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, io};

    #[test]
    fn rereads_text_if_it_appears_after_an_empty_read() {
        let mut values = ["", "next"].into_iter();
        let value = optional_text_with(
            || Ok(values.next().unwrap().to_owned()),
            || true,
            || panic!("text format is present"),
        )
        .unwrap();
        assert_eq!(value.as_deref(), Some("next"));
    }

    #[test]
    fn reread_preserves_a_genuine_empty_text_value() {
        let reads = Cell::new(0);
        let value = optional_text_with(
            || {
                reads.set(reads.get() + 1);
                Ok(String::new())
            },
            || true,
            || panic!("text format is present"),
        )
        .unwrap();
        assert_eq!(value.as_deref(), Some(""));
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn empty_read_without_text_format_is_ignored() {
        let reads = Cell::new(0);
        let value = optional_text_with(
            || {
                reads.set(reads.get() + 1);
                Ok(String::new())
            },
            || false,
            || Ok(()),
        )
        .unwrap();
        assert_eq!(value, None);
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn reread_errors_remain_visible_when_text_is_present() {
        let mut calls = 0;
        let result = optional_text_with(
            || {
                calls += 1;
                if calls == 1 {
                    Ok(String::new())
                } else {
                    Err(io::Error::other("clipboard inaccessible").into())
                }
            },
            || true,
            || Ok(()),
        );
        assert!(result.is_err());
    }

    #[test]
    fn empty_clipboard_is_rechecked_up_to_three_times() {
        let mut values = [
            ClipboardState::Empty,
            ClipboardState::Empty,
            ClipboardState::Empty,
            ClipboardState::Present(Some("next".to_owned())),
        ]
        .into_iter();
        let result = retry_empty_clipboard(
            || Ok::<_, io::Error>(values.next().unwrap()),
            Duration::ZERO,
        )
        .unwrap();
        assert_eq!(result.as_deref(), Some("next"));
    }

    #[test]
    fn empty_clipboard_stops_after_three_retries() {
        let reads = Cell::new(0);
        let result = retry_empty_clipboard(
            || {
                reads.set(reads.get() + 1);
                Ok::<_, io::Error>(ClipboardState::Empty)
            },
            Duration::ZERO,
        )
        .unwrap();
        assert_eq!(result, None);
        assert_eq!(reads.get(), 4);
    }

    #[test]
    fn present_clipboard_values_do_not_retry() {
        for value in [Some("".to_owned()), None] {
            let reads = Cell::new(0);
            let result = retry_empty_clipboard(
                || {
                    reads.set(reads.get() + 1);
                    Ok::<_, io::Error>(ClipboardState::Present(value.clone()))
                },
                Duration::ZERO,
            )
            .unwrap();
            assert_eq!(result, value);
            assert_eq!(reads.get(), 1);
        }
    }

    #[test]
    fn recheck_errors_are_propagated() {
        let result = retry_empty_clipboard(
            || Err::<ClipboardState, _>(io::Error::other("clipboard inaccessible")),
            Duration::ZERO,
        );
        assert!(result.is_err());
    }
}
