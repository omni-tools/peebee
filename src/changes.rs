pub struct Changes<R> {
    read: R,
    previous: String,
}

impl<R, E> Changes<R>
where
    R: FnMut() -> Result<String, E>,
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
            let current = (self.read)()?;
            if current != self.previous {
                self.previous.clone_from(&current);
                return Ok(Some(current));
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
            Changes::new(|| Ok::<_, io::Error>(values.next().unwrap().to_string())).unwrap();
        assert_eq!(changes.next(|| {}, || false).unwrap(), Some(String::new()));
        assert_eq!(changes.next(|| {}, || false).unwrap(), Some("next".into()));
    }

    #[test]
    fn cancellation_stops_without_reading_again() {
        let reads = Cell::new(0);
        let mut changes = Changes::new(|| {
            reads.set(reads.get() + 1);
            Ok::<_, io::Error>("initial".into())
        })
        .unwrap();
        assert_eq!(changes.next(|| {}, || true).unwrap(), None);
        assert_eq!(reads.get(), 1);
    }
}
