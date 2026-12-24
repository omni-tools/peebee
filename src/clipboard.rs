use clipboard_rs::{Clipboard, ClipboardContext};
use std::error::Error;

type ClipboardError = Box<dyn Error + Send + Sync>;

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

    pub fn set_text(&self, text: String) -> Result<(), ClipboardError> {
        match self {
            Self::System(clipboard) => clipboard.set_text(text),
            #[cfg(feature = "acceptance-testing")]
            Self::TestFile(path) => Ok(std::fs::write(path, text)?),
        }
    }
}
