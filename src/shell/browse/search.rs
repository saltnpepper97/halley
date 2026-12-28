//! The search above the mosaic: what matches, and how much room its field takes.

use std::ops::Range;

/// Space between the field and the text in it.
pub(crate) const PADDING: (i32, i32) = (18, 11);

/// Where `query` is in `text`. Case and spaces do not count.
pub(crate) fn find(text: &str, query: &str) -> Option<Range<usize>> {
    let query = query
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect::<Vec<_>>();
    if query.is_empty() {
        return Some(0..0);
    }
    let letters = text
        .char_indices()
        .filter(|(_, letter)| !letter.is_whitespace())
        .flat_map(|(at, letter)| {
            let end = at + letter.len_utf8();
            letter.to_lowercase().map(move |lower| (lower, at, end))
        })
        .collect::<Vec<_>>();
    letters
        .windows(query.len())
        .find(|part| part.iter().map(|(letter, ..)| letter).eq(&query))
        .map(|part| part[0].1..part[part.len() - 1].2)
}

/// Text cut into what comes before a match, the match, and the rest.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Marked {
    pub before: String,
    pub hit: String,
    pub after: String,
}

/// What to write under a picture in at most `room` letters, so that what matches
/// can be seen. An app's name is only added when it is what matches.
pub(crate) fn caption(title: &str, app: Option<&str>, query: &str, room: usize) -> Marked {
    let title = title.trim();
    let hit = find(title, query).filter(|hit| !hit.is_empty());
    let by_app = app.filter(|_| hit.is_none()).and_then(|app| {
        let hit = find(app, query).filter(|hit| !hit.is_empty())?;
        Some((app, hit))
    });
    if let Some((app, hit)) = by_app {
        let left = room.saturating_sub(app.chars().count() + 3).max(3);
        let start = format!("{} · ", shorten(title, left));
        let hit = start.len() + hit.start..start.len() + hit.end;
        return cut(&format!("{start}{app}"), hit, room);
    }
    cut(title, hit.unwrap_or(0..0), room)
}

/// The start of `text`, with an ellipsis where it was cut.
pub(crate) fn shorten(text: &str, room: usize) -> String {
    match text.char_indices().nth(room) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_string(),
    }
}

/// The end of `text`, with an ellipsis where it was cut.
pub(crate) fn tail(text: &str, room: usize) -> String {
    let skip = text.chars().count().saturating_sub(room);
    match text.char_indices().nth(skip) {
        Some((start, _)) if skip > 0 => format!("…{}", &text[start..]),
        _ => text.to_string(),
    }
}

fn cut(text: &str, hit: Range<usize>, room: usize) -> Marked {
    let (before, rest) = text.split_at(hit.start);
    let (hit, after) = rest.split_at(hit.end - hit.start);
    let length = |text: &str| text.chars().count();
    // Give up the start of the text rather than the match.
    let before = tail(before, room.saturating_sub(length(hit)));
    let left = room.saturating_sub(length(&before) + length(hit));
    Marked {
        after: shorten(after, left),
        before,
        hit: hit.to_string(),
    }
}

/// The size of the text in the field.
pub(crate) fn text_size(config: &halley_config::Browse, usual: u16) -> u16 {
    config
        .search_text_size
        .unwrap_or_else(|| usual.saturating_add(usual / 4))
}

/// The height of the field while nobody types.
pub(crate) fn height(config: &halley_config::Browse, usual: u16) -> i32 {
    i32::from(text_size(config, usual)) * 3 / 2 + 2 * PADDING.1
}

/// How far below the top of the usable area the field is.
pub(crate) fn top(config: &halley_config::Browse, usual: u16) -> i32 {
    let swelling = height(config, usual) as f32 * (config.search_grow - 1.0) / 2.0;
    config.gap.max(12) + swelling.ceil() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(before: &str, hit: &str, after: &str) -> Marked {
        Marked {
            before: before.into(),
            hit: hit.into(),
            after: after.into(),
        }
    }

    #[test]
    fn a_match_is_found_across_spaces_and_case() {
        assert_eq!(find("Open a New Tab", "newt"), Some(7..12));
        assert_eq!(find("Open a New Tab", "new t"), Some(7..12));
        assert_eq!(find("Open a New Tab", "new "), Some(7..10));
        assert_eq!(find("Ärger", "är"), Some(0..3));
        assert_eq!(find("Mail", ""), Some(0..0));
        assert_eq!(find("Mail", "x"), None);
    }

    #[test]
    fn a_caption_always_shows_what_matches() {
        assert_eq!(
            caption("Open a New Tab", None, "newt", 40),
            marked("Open a ", "New T", "ab")
        );
        assert_eq!(caption("Inbox", Some("Mail"), "", 40).before, "");
        assert_eq!(
            caption("Inbox", Some("Mail"), "ai", 40),
            marked("Inbox · M", "ai", "l")
        );
        let long = caption("one two three four five", None, "five", 10);
        assert_eq!(long, marked("… four ", "five", ""));
        let cut = caption("one two three four five", None, "one", 7);
        assert_eq!(cut, marked("", "one", " two…"));
    }

    #[test]
    fn long_queries_show_their_end() {
        assert_eq!(tail("firefox", 3), "…fox");
        assert_eq!(tail("fox", 3), "fox");
    }
}
