pub struct Changes<R> {
    read: R,
    previous: Option<String>,
}

impl<R, E> Changes<R>
where
    R: FnMut() -> Result<Option<String>, E>,
{
    pub fn new(mut read: R) -> Result<Self, E> {
        let previous = read()?;
        Ok(Self { read, previous })
    }

    pub fn next(
        &mut self,
        mut pause: impl FnMut(),
        mut stop: impl FnMut() -> bool,
    ) -> Result<Option<String>, E> {
        loop {
            if stop() {
                return Ok(None);
            }
            pause();
            if stop() {
                return Ok(None);
            }
            if let Some(current) = (self.read)()? {
                if self.previous.as_ref() != Some(&current) {
                    self.previous = Some(current.clone());
                    return Ok(Some(current));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, io};

    #[test]
    fn skips_duplicates_and_detects_empty_and_later_values() {
        let mut values = ["initial", "initial", "", "", "next"].into_iter();
        let mut changes =
            Changes::new(|| Ok::<_, io::Error>(Some(values.next().unwrap().to_string()))).unwrap();
        assert_eq!(changes.next(|| {}, || false).unwrap(), Some(String::new()));
        assert_eq!(changes.next(|| {}, || false).unwrap(), Some("next".into()));
    }

    #[test]
    fn cancellation_stops_without_reading_again() {
        let reads = Cell::new(0);
        let mut changes = Changes::new(|| {
            reads.set(reads.get() + 1);
            Ok::<_, io::Error>(Some("initial".into()))
        })
        .unwrap();
        assert_eq!(changes.next(|| {}, || true).unwrap(), None);
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn skips_nontext_without_losing_the_previous_text() {
        let mut values = [Some("same"), None, Some("same"), Some("next")].into_iter();
        let mut changes =
            Changes::new(|| Ok::<_, io::Error>(values.next().unwrap().map(str::to_owned))).unwrap();
        assert_eq!(
            changes.next(|| {}, || false).unwrap().as_deref(),
            Some("next")
        );
    }

    #[test]
    fn accepts_text_after_nontext_initial_value_and_propagates_errors() {
        let mut values = [None, Some("")].into_iter();
        let mut changes =
            Changes::new(|| Ok::<_, io::Error>(values.next().unwrap().map(str::to_owned))).unwrap();
        assert_eq!(changes.next(|| {}, || false).unwrap().as_deref(), Some(""));

        let mut calls = 0;
        let mut changes = Changes::new(|| {
            calls += 1;
            if calls == 1 {
                Ok(None)
            } else {
                Err(io::Error::other("clipboard inaccessible"))
            }
        })
        .unwrap();
        assert!(changes.next(|| {}, || false).is_err());
    }
}
