use std::fmt;

/// Where in the config a problem is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// A setting, by its dotted path.
    Setting(String),
    /// The first line holding this text in quotes, such as a key binding.
    Quoted(String),
    Unknown,
}

/// One thing wrong with a config, as shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub place: Place,
    pub message: String,
}

impl Problem {
    /// `message` follows the setting's path: "must be true or false".
    pub(crate) fn setting(path: &str, message: String) -> Self {
        Self {
            place: Place::Setting(path.to_string()),
            message: format!("{path} {message}"),
        }
    }

    /// A message that may start with the setting's path, such as
    /// "input.repeat-rate must be between 0 and 1000".
    pub(crate) fn found_in_message(message: String) -> Self {
        let first = message.split([' ', ':']).next().unwrap_or_default();
        let place = if first.contains('.') {
            Place::Setting(first.replace('_', "-"))
        } else {
            Place::Unknown
        };
        Self { place, message }
    }

    /// The line it is on, counted from 1. `None` when it is not in `source`,
    /// for instance because it is in a gathered file.
    pub(crate) fn line_in(&self, source: &str) -> Option<usize> {
        match &self.place {
            Place::Setting(path) => setting_line(source, path),
            Place::Quoted(text) => {
                let quoted = format!("\"{text}\"");
                source
                    .lines()
                    .position(|line| !line.trim_start().starts_with('#') && line.contains(&quoted))
                    .map(|index| index + 1)
            }
            Place::Unknown => None,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

fn setting_line(source: &str, wanted: &str) -> Option<usize> {
    // `None` is an `if` block, which has an end but no name.
    let mut blocks: Vec<Option<String>> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('@') {
            continue;
        }
        let words = line.split(" #").next().unwrap_or(line).trim_end();
        if words == "end" || words == "endif" {
            blocks.pop();
            continue;
        }
        if words.starts_with("else") && words.ends_with(':') {
            continue;
        }
        if words.starts_with("if ") {
            blocks.push(None);
            continue;
        }
        let key = words
            .split(|c: char| c.is_whitespace() || c == '=' || c == ':')
            .next()
            .unwrap_or(words)
            .replace('_', "-");
        let path = blocks
            .iter()
            .flatten()
            .map(String::as_str)
            .chain([key.as_str()])
            .collect::<Vec<_>>()
            .join(".");
        if path == wanted {
            return Some(index + 1);
        }
        if words.ends_with(':') {
            blocks.push(Some(key));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_by_its_whole_path() {
        let source = "# blur\neffects:\n  blur: # soft\n    radius 3\n  end\nend\nbearings:\n  if x exists:\n    fade_distance 9\n  endif\n  blur flase\nend\n";
        let line = |path: &str| Problem::setting(path, String::new()).line_in(source);
        assert_eq!(line("bearings.blur"), Some(11));
        assert_eq!(line("bearings.fade-distance"), Some(9));
        assert_eq!(line("effects.blur.radius"), Some(4));
        assert_eq!(line("effects.radius"), None);
    }
}
