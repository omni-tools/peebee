pub struct Snapshot {
    #[cfg(any(test, feature = "acceptance-testing"))]
    pub revision: Vec<u8>,
    pub text: Option<String>,
}

#[cfg(any(test, feature = "acceptance-testing"))]
pub fn wait_for_change<R, P, E>(mut read: R, mut pause: P, any: bool) -> Result<Option<String>, E>
where
    R: FnMut() -> Result<Snapshot, E>,
    P: FnMut(),
{
    let initial = read()?;
    let previous_revision = initial.revision;
    let previous_text = initial.text;
    loop {
        pause();
        let current = read()?;
        if any {
            if current.revision != previous_revision {
                return Ok(current.text);
            }
        } else if let Some(text) = current.text {
            if previous_text.as_ref() != Some(&text) {
                return Ok(Some(text));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    fn snapshot(revision: u8, text: Option<&str>) -> Snapshot {
        Snapshot {
            revision: vec![revision],
            text: text.map(str::to_owned),
        }
    }

    #[test]
    fn text_wait_skips_unsupported_values_and_duplicates() {
        let mut values = [
            snapshot(1, Some("same")),
            snapshot(2, None),
            snapshot(3, Some("same")),
            snapshot(4, Some("next")),
        ]
        .into_iter();
        let result =
            wait_for_change(|| Ok::<_, io::Error>(values.next().unwrap()), || {}, false).unwrap();
        assert_eq!(result.as_deref(), Some("next"));
    }

    #[test]
    fn text_wait_can_start_without_text() {
        let mut values = [snapshot(1, None), snapshot(2, None), snapshot(3, Some(""))].into_iter();
        let result =
            wait_for_change(|| Ok::<_, io::Error>(values.next().unwrap()), || {}, false).unwrap();
        assert_eq!(result.as_deref(), Some(""));
    }

    #[test]
    fn any_wait_returns_unsupported_or_repeated_text_on_change() {
        let mut values = [
            snapshot(1, Some("one")),
            snapshot(1, Some("one")),
            snapshot(2, None),
        ]
        .into_iter();
        assert_eq!(
            wait_for_change(|| Ok::<_, io::Error>(values.next().unwrap()), || {}, true).unwrap(),
            None
        );
        let mut values = [snapshot(1, Some("one")), snapshot(2, Some("one"))].into_iter();
        assert_eq!(
            wait_for_change(|| Ok::<_, io::Error>(values.next().unwrap()), || {}, true)
                .unwrap()
                .as_deref(),
            Some("one")
        );
    }

    #[test]
    fn propagates_read_errors() {
        let mut calls = 0;
        let result = wait_for_change(
            || {
                calls += 1;
                if calls == 1 {
                    Ok(snapshot(1, None))
                } else {
                    Err(io::Error::other("clipboard inaccessible"))
                }
            },
            || {},
            false,
        );
        assert!(result.is_err());
    }
}
