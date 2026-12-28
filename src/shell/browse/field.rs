//! What is typed into the search, with a caret and a selection, edited with the
//! keys every text field uses.

use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Field {
    text: String,
    /// Both are places in `text`, never inside a letter. What lies between them
    /// is selected.
    caret: usize,
    anchor: usize,
}

/// Where the caret goes, or how far a deletion reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Back,
    Forward,
    WordBack,
    WordForward,
    Start,
    End,
    /// A place in the text, as from the mouse.
    At(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    Insert(String),
    /// Delete the selection, or else as far as this.
    Delete(Reach),
    /// Move the caret, and select on the way if the second is set.
    Move(Reach, bool),
    SelectAll,
}

impl Field {
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn caret(&self) -> usize {
        self.caret
    }

    pub(crate) fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::Insert(text) => self.replace(self.selection(), &text),
            Edit::Delete(reach) => {
                let mut range = self.selection();
                if range.is_empty() {
                    let to = self.reach(reach);
                    range = self.caret.min(to)..self.caret.max(to);
                }
                self.replace(range, "");
            }
            Edit::Move(reach, select) => {
                let selected = self.selection();
                self.caret = match reach {
                    // Leaving a selection goes to the end of it on that side.
                    Reach::Back if !select && !selected.is_empty() => selected.start,
                    Reach::Forward if !select && !selected.is_empty() => selected.end,
                    _ => self.reach(reach),
                };
                if !select {
                    self.anchor = self.caret;
                }
            }
            Edit::SelectAll => {
                self.anchor = 0;
                self.caret = self.text.len();
            }
        }
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.caret = range.start + text.len();
        self.anchor = self.caret;
        self.text.replace_range(range, text);
    }

    fn reach(&self, reach: Reach) -> usize {
        let (before, after) = self.text.split_at(self.caret);
        // A word starts where letters or digits follow something else.
        let part = |letter: char| letter.is_alphanumeric();
        match reach {
            Reach::Back => before.char_indices().next_back().map_or(0, |(at, _)| at),
            Reach::Forward => {
                self.caret + after.chars().next().map_or(0, |letter| letter.len_utf8())
            }
            Reach::WordBack => before
                .trim_end_matches(|letter| !part(letter))
                .trim_end_matches(part)
                .len(),
            Reach::WordForward => {
                self.text.len()
                    - after
                        .trim_start_matches(|letter| !part(letter))
                        .trim_start_matches(part)
                        .len()
            }
            Reach::Start => 0,
            Reach::End => self.text.len(),
            Reach::At(at) => {
                let mut at = at.min(self.text.len());
                while !self.text.is_char_boundary(at) {
                    at -= 1;
                }
                at
            }
        }
    }

    /// The part to show in `room` letters, which always has the caret in it.
    pub(crate) fn window(&self, room: usize) -> Range<usize> {
        let length = self.text.chars().count();
        if length <= room {
            return 0..self.text.len();
        }
        let caret = self.text[..self.caret].chars().count();
        let first = (length - room).min(caret);
        let at = |letter: usize| {
            self.text
                .char_indices()
                .nth(letter)
                .map_or(self.text.len(), |(at, _)| at)
        };
        at(first)..at(first + room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Field {
        let mut field = Field::default();
        field.edit(Edit::Insert(text.into()));
        field
    }

    #[test]
    fn letters_go_where_the_caret_is() {
        let mut field = typed("frefox");
        field.edit(Edit::Move(Reach::Start, false));
        field.edit(Edit::Move(Reach::Forward, false));
        field.edit(Edit::Insert("i".into()));
        assert_eq!((field.text(), field.caret()), ("firefox", 2));
        field.edit(Edit::Delete(Reach::Forward));
        field.edit(Edit::Delete(Reach::Back));
        assert_eq!(field.text(), "fefox");
        field.edit(Edit::Move(Reach::End, false));
        field.edit(Edit::Delete(Reach::Forward));
        assert_eq!(field.text(), "fefox", "nothing after the end");
    }

    #[test]
    fn a_selection_is_replaced_or_deleted_as_one() {
        let mut field = typed("Ärger");
        field.edit(Edit::SelectAll);
        assert_eq!(field.selection(), 0..field.text().len());
        field.edit(Edit::Insert("ok".into()));
        assert_eq!(field.text(), "ok");
        field.edit(Edit::Move(Reach::Back, true));
        field.edit(Edit::Delete(Reach::Back));
        assert_eq!(field.text(), "o");
        field.edit(Edit::SelectAll);
        field.edit(Edit::Move(Reach::Back, false));
        assert_eq!((field.caret(), field.selection()), (0, 0..0));
    }

    #[test]
    fn the_mouse_never_lands_inside_a_letter() {
        let mut field = typed("aÄb");
        field.edit(Edit::Move(Reach::At(2), false));
        assert_eq!(field.caret(), 1);
        field.edit(Edit::Move(Reach::At(99), true));
        assert_eq!(field.selection(), 1..4);
    }

    #[test]
    fn words_end_at_punctuation() {
        let mut field = typed("main.rs-é2");
        field.edit(Edit::Delete(Reach::WordBack));
        assert_eq!(field.text(), "main.rs-");
        field.edit(Edit::Move(Reach::WordBack, false));
        assert_eq!(field.caret(), 5);
        field.edit(Edit::Move(Reach::WordBack, false));
        field.edit(Edit::Move(Reach::WordForward, false));
        assert_eq!(field.caret(), 4);
        field.edit(Edit::Delete(Reach::Start));
        assert_eq!(field.text(), ".rs-");
    }

    #[test]
    fn a_long_search_shows_the_part_with_the_caret() {
        let mut field = typed("abcdefghij");
        assert_eq!(field.window(4), 6..10);
        assert_eq!(field.window(20), 0..10);
        field.edit(Edit::Move(Reach::Start, false));
        assert_eq!(field.window(4), 0..4);
    }
}
