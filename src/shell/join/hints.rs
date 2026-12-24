//! Letters that name windows.

/// A different name for each of `count` windows, none the start of another, so
/// a name is complete as soon as it is typed. One letter each while there are
/// enough, and as few names as possible with more.
pub(super) fn hints(letters: &str, without: &[char], count: usize) -> Vec<String> {
    let letters = letters
        .chars()
        .filter(|letter| !without.contains(letter))
        .collect::<Vec<_>>();
    if letters.len() < 2 {
        // Nothing can be told apart. The pointer still works.
        return letters
            .iter()
            .map(char::to_string)
            .chain(std::iter::repeat(String::new()))
            .take(count)
            .collect();
    }
    let mut names = std::collections::VecDeque::from([String::new()]);
    // The least handy name makes room by starting several longer ones.
    while names.len() < count || names.front().is_some_and(String::is_empty) {
        let name = if names.front().is_some_and(String::is_empty) {
            names.pop_front()
        } else {
            let shortest = names.iter().map(String::len).min().unwrap_or(0);
            let last = names.iter().rposition(|name| name.len() == shortest);
            last.and_then(|last| names.remove(last))
        }
        .unwrap_or_default();
        names.extend(letters.iter().map(|letter| format!("{name}{letter}")));
    }
    names.into_iter().take(count).collect()
}

#[cfg(test)]
mod tests {
    use super::hints;

    #[test]
    fn every_window_gets_its_own_name() {
        assert_eq!(hints("asdf", &[], 3), ["a", "s", "d"]);
        assert_eq!(hints("asdf", &['s'], 3), ["a", "d", "f"]);
        assert_eq!(hints("asd", &[], 5), ["a", "s", "da", "ds", "dd"]);
        for count in 0..80 {
            let names = hints("asdf", &[], count);
            assert_eq!(names.len(), count);
            for (index, name) in names.iter().enumerate() {
                assert!(!name.is_empty());
                assert!(
                    names
                        .iter()
                        .enumerate()
                        .all(|(other, longer)| other == index || !longer.starts_with(name)),
                    "{name} in {names:?}"
                );
            }
        }
    }
}
