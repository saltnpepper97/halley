//! Reads settings out of a loaded config and keeps track of what is wrong
//! with it.
//!
//! A section parser asks a [`Reader`] for each setting by its current key.
//! A value of the wrong kind is an error. A number outside its limits is a
//! warning, and the nearest allowed value is used. Asking for a key also
//! teaches the reader that the key exists, so once every section is parsed
//! [`Reader::finish`] can point out names that nothing asked for.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::fmt::Display;
use std::ops::RangeInclusive;

use rune_cfg::ast::{Condition, Document, ObjectItem, Value};
use rune_cfg::{RuneConfig, RuneError};

use crate::problem::{Place, Problem};
use crate::suggest::closest;

/// Sections that read the config themselves and reject unknown names.
const SELF_CHECKED_SECTIONS: &[&str] = &["autostart", "env", "input", "keybinds", "rules", "view"];

/// Everything found wrong with a config.
#[derive(Debug, Default)]
pub(crate) struct Findings {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

pub(crate) struct Reader {
    root: Vec<ObjectItem>,
    /// Every accepted spelling of every setting asked for.
    known: RefCell<BTreeSet<String>>,
    /// Their current spellings, the only ones worth suggesting.
    current: RefCell<BTreeSet<String>>,
    findings: RefCell<Findings>,
}

/// A type a setting can have.
pub(crate) trait Setting: Sized {
    const EXPECTED: &'static str;
    fn read(value: &Value) -> Option<Self>;
}

impl Setting for bool {
    const EXPECTED: &'static str = "true or false";
    fn read(value: &Value) -> Option<Self> {
        match value {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }
}

impl Setting for String {
    const EXPECTED: &'static str = "text in quotes";
    fn read(value: &Value) -> Option<Self> {
        match value {
            Value::String(value) => Some(value.clone()),
            _ => None,
        }
    }
}

macro_rules! number_setting {
    ($expected:literal, $accepts:expr, $($kind:ty),+) => {$(
        impl Setting for $kind {
            const EXPECTED: &'static str = $expected;
            fn read(value: &Value) -> Option<Self> {
                let accepts: fn(f64, f64, f64) -> bool = $accepts;
                match value {
                    Value::Number(number)
                        if accepts(*number, <$kind>::MIN as f64, <$kind>::MAX as f64) =>
                    {
                        Some(*number as $kind)
                    }
                    _ => None,
                }
            }
        }
    )+};
}

number_setting!("a number", |number, _, _| number.is_finite(), f32, f64);
number_setting!(
    "a whole number",
    |number, min, max| number.fract() == 0.0 && (min..=max).contains(&number),
    i32
);
number_setting!(
    "a whole number, 0 or more",
    |number, min, max| number.fract() == 0.0 && (min..=max).contains(&number),
    u32,
    u64
);

/// `snake_case` and `kebab-case` name the same setting.
pub(crate) fn normal(key: &str) -> String {
    key.replace('_', "-")
}

/// The first field named `name`, which is the one that counts.
fn item<'a>(items: &'a [ObjectItem], name: &str) -> Option<&'a Value> {
    items.iter().find_map(|item| match item {
        ObjectItem::Assign(key, value) if normal(key) == name => Some(value.primary()),
        _ => None,
    })
}

fn describe(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Reference(path) => path.join("."),
        Value::Object(_) => "a block".to_string(),
        Value::Array(_) => "a list".to_string(),
        _ => "something else".to_string(),
    }
}

impl Reader {
    pub fn new(config: &RuneConfig) -> Result<Self, RuneError> {
        let root = match config.get_value("")? {
            Value::Object(items) => items,
            _ => Vec::new(),
        };
        Ok(Self {
            root,
            known: RefCell::default(),
            current: RefCell::default(),
            findings: RefCell::default(),
        })
    }

    /// The value of a setting that may be left out.
    pub fn optional<T: Setting>(&self, key: &str) -> Option<T> {
        self.checked(key, T::EXPECTED, T::read)
    }

    pub fn get<T: Setting>(&self, key: &str, default: T) -> T {
        self.optional(key).unwrap_or(default)
    }

    /// A number with limits. One outside them warns and uses the nearest limit.
    pub fn ranged<T>(&self, key: &str, default: T, limits: RangeInclusive<T>) -> T
    where
        T: Setting + PartialOrd + Copy + Display,
    {
        self.optional_ranged(key, limits).unwrap_or(default)
    }

    pub fn optional_ranged<T>(&self, key: &str, limits: RangeInclusive<T>) -> Option<T>
    where
        T: Setting + PartialOrd + Copy + Display,
    {
        let value = self.optional::<T>(key)?;
        let (min, max) = (*limits.start(), *limits.end());
        let used = if value < min {
            min
        } else if value > max {
            max
        } else {
            return Some(value);
        };
        self.warn_setting(
            key,
            format!("must be from {min} to {max}, got {value}; using {used}"),
        );
        Some(used)
    }

    /// Text that `parse` understands. `expected` completes "must be ...".
    pub fn parsed<T>(
        &self,
        key: &str,
        expected: &str,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> Option<T> {
        self.checked(key, expected, |value| match value {
            Value::String(text) => parse(text),
            _ => None,
        })
    }

    /// One of a fixed set of words. A value may have more than one accepted
    /// word; the first is the one named in errors.
    pub fn choice<T: Copy + PartialEq>(&self, key: &str, default: T, choices: &[(&str, T)]) -> T {
        let mut named = Vec::new();
        let mut words = Vec::new();
        for (word, value) in choices {
            if !named.contains(value) {
                named.push(*value);
                words.push(format!("{word:?}"));
            }
        }
        let expected = match words.as_slice() {
            [first @ .., last] if !first.is_empty() => format!("{} or {last}", first.join(", ")),
            _ => words.concat(),
        };
        self.parsed(key, &expected, |text| {
            let text = normal(&text.trim().to_ascii_lowercase());
            choices
                .iter()
                .find(|(word, _)| *word == text)
                .map(|(_, value)| *value)
        })
        .unwrap_or(default)
    }

    /// An opaque hex colour, or `default`.
    pub fn rgb(&self, key: &str, default: [f32; 3]) -> [f32; 3] {
        self.parsed(
            key,
            "a hex colour such as \"#d65d26\"",
            crate::color::parse_hex_rgb,
        )
        .unwrap_or(default)
    }

    /// A setting Halley refuses, with the reason or what to use instead.
    pub fn reject(&self, key: &str, reason: &str) {
        // Not an older spelling's setting, and never one to suggest.
        self.known.borrow_mut().insert(key.to_string());
        if self.value(key).is_some() {
            self.error_setting(key, reason.to_string());
        }
    }

    /// The names users chose themselves inside the block at `path`. Reading
    /// each is up to the caller.
    pub fn names_of(&self, path: &str) -> Vec<String> {
        let Some(Value::Object(items)) = self.value(path) else {
            return Vec::new();
        };
        if items.is_empty() {
            self.known.borrow_mut().insert(path.to_string());
        }
        items
            .iter()
            .filter_map(|item| match item {
                ObjectItem::Assign(key, _) => Some(normal(key)),
                _ => None,
            })
            .collect()
    }

    /// A value that is checked elsewhere.
    pub fn peek(&self, path: &str) -> Option<&Value> {
        self.value(path)
    }

    /// The result of a section that checks itself.
    pub fn section<T: Default, E: Into<Problem>>(&self, parsed: Result<T, E>) -> T {
        parsed.unwrap_or_else(|error| {
            self.findings.borrow_mut().errors.push(error.into());
            T::default()
        })
    }

    pub fn warn(&self, problem: Problem) {
        self.findings.borrow_mut().warnings.push(problem);
    }

    /// Everything wrong with the config, including names nothing asked for.
    /// Call it once every section has been parsed. `document` is the config
    /// as written, used to tell a user's own variables from mistakes.
    pub fn finish(self, document: Option<&Document>) -> Findings {
        self.check_top_level(document);
        self.findings.into_inner()
    }

    /// A setting `parse` accepts. `expected` completes "must be ...".
    pub fn checked<T>(
        &self,
        key: &str,
        expected: &str,
        parse: impl FnOnce(&Value) -> Option<T>,
    ) -> Option<T> {
        let (path, value) = self.set(key)?;
        let parsed = parse(value);
        if parsed.is_none() {
            self.error_setting(
                &path,
                format!("must be {expected}, got {}", describe(value)),
            );
        }
        parsed
    }

    /// The spelling of `key` the config uses, with its value.
    fn set(&self, key: &str) -> Option<(String, &Value)> {
        self.current.borrow_mut().insert(key.to_string());
        let spellings = crate::aliases::spellings(key);
        self.known.borrow_mut().extend(spellings.iter().cloned());
        spellings
            .into_iter()
            .find_map(|path| self.value(&path).map(|value| (path, value)))
    }

    fn value(&self, path: &str) -> Option<&Value> {
        let mut segments = path.split('.');
        let mut value = item(&self.root, segments.next()?)?;
        for segment in segments {
            let Value::Object(fields) = value else {
                return None;
            };
            value = item(fields, segment)?;
        }
        Some(value)
    }

    fn error_setting(&self, path: &str, message: String) {
        self.findings
            .borrow_mut()
            .errors
            .push(Problem::setting(path, message));
    }

    fn warn_setting(&self, path: &str, message: String) {
        self.warn(Problem::setting(path, message));
    }

    fn is_section(&self, path: &str) -> bool {
        let prefix = format!("{path}.");
        self.known
            .borrow()
            .range(prefix.clone()..)
            .next()
            .is_some_and(|key| key.starts_with(&prefix))
    }

    /// The names a config can use inside `parent`, or at the top level.
    fn names_in(&self, parent: &str) -> BTreeSet<String> {
        let prefix = if parent.is_empty() {
            String::new()
        } else {
            format!("{parent}.")
        };
        self.current
            .borrow()
            .iter()
            .filter_map(|key| key.strip_prefix(&prefix)?.split('.').next())
            .map(str::to_string)
            .collect()
    }

    fn check_top_level(&self, document: Option<&Document>) {
        let mut names = self.names_in("");
        names.extend(SELF_CHECKED_SECTIONS.iter().map(|name| name.to_string()));
        let mut seen = HashSet::new();
        for item in &self.root {
            let ObjectItem::Assign(key, value) = item else {
                continue;
            };
            let name = normal(key);
            let first = seen.insert(name.clone());
            if SELF_CHECKED_SECTIONS.contains(&name.as_str()) {
                // Repeated `rules:` add up, and `view:` refuses a second one.
                if !first && !matches!(name.as_str(), "rules" | "view") {
                    self.warn_repeated(&name);
                }
                continue;
            }
            if self.is_section(&name) {
                match value {
                    Value::Object(_) if !first => self.warn_repeated(&name),
                    Value::Object(items) => self.check_names(items, &name),
                    value => self.error_not_a_block(&name, value),
                }
                continue;
            }
            let block = matches!(value, Value::Object(_));
            if block && crate::aliases::is_retired(&name) {
                self.warn_retired(&name);
                continue;
            }
            // The top level also holds the user's own variables.
            if document.is_some_and(|document| mentions(document, key)) {
                continue;
            }
            let suggestion = closest(&name, names.iter().map(String::as_str));
            if block || suggestion.is_some() {
                self.warn_unknown(&name, suggestion);
            }
        }
    }

    fn check_names(&self, items: &[ObjectItem], parent: &str) {
        let mut seen = HashSet::new();
        for item in items {
            let ObjectItem::Assign(key, value) = item else {
                continue;
            };
            let path = format!("{parent}.{}", normal(key));
            if !seen.insert(path.clone()) {
                self.warn_repeated(&path);
            } else if self.known.borrow().contains(&path) {
                // Its value was checked when its section read it.
            } else if self.is_section(&path) {
                match value.primary() {
                    Value::Object(items) => self.check_names(items, &path),
                    value => self.error_not_a_block(&path, value),
                }
            } else if crate::aliases::is_retired(&path) {
                self.warn_retired(&path);
            } else {
                let names = self.names_in(parent);
                let suggestion = closest(&normal(key), names.iter().map(String::as_str))
                    .map(|name| format!("{parent}.{name}"));
                self.warn_unknown(&path, suggestion.as_deref());
            }
        }
    }

    fn error_not_a_block(&self, path: &str, value: &Value) {
        let name = path.rsplit('.').next().unwrap_or(path);
        self.error_setting(
            path,
            format!(
                "is a block, written `{name}:` with its settings and `end`, got {}",
                describe(value)
            ),
        );
    }

    fn warn_unknown(&self, path: &str, suggestion: Option<&str>) {
        self.warn_setting(
            path,
            match suggestion {
                Some(name) => format!("is not a setting; did you mean `{name}`?"),
                None => "is not a setting, so it does nothing".to_string(),
            },
        );
    }

    fn warn_retired(&self, path: &str) {
        self.warn_setting(path, "is no longer used and can be deleted".to_string());
    }

    fn warn_repeated(&self, path: &str) {
        self.warn(Problem {
            // The first one is fine, so do not point at it.
            place: Place::Unknown,
            message: format!("{path} is set more than once; only the first counts"),
        });
    }
}

/// Whether anything in the config refers to the variable `name`.
fn mentions(document: &Document, name: &str) -> bool {
    document
        .globals
        .iter()
        .chain(&document.items)
        .any(|(_, value)| value_mentions(value, name))
}

fn value_mentions(value: &Value, name: &str) -> bool {
    match value {
        // `name.key`, `$var.name` and `$var.name.key`.
        Value::Reference(path) => path.iter().take(2).any(|segment| segment == name),
        Value::String(text) => text.contains(&format!("$var.{name}")),
        Value::Array(values) | Value::Interpolated(values) => {
            values.iter().any(|value| value_mentions(value, name))
        }
        Value::Object(items) => items_mention(items, name),
        Value::Conditional(conditional) => {
            condition_mentions(&conditional.condition, name)
                || value_mentions(&conditional.then_value, name)
                || conditional
                    .else_value
                    .as_ref()
                    .is_some_and(|value| value_mentions(value, name))
        }
        Value::Annotated(annotated) => {
            value_mentions(&annotated.value, name)
                || annotated
                    .attributes
                    .iter()
                    .any(|(_, value)| value_mentions(value, name))
        }
        Value::Number(_) | Value::Bool(_) | Value::Regex(_) | Value::Null => false,
    }
}

fn items_mention(items: &[ObjectItem], name: &str) -> bool {
    items.iter().any(|item| match item {
        ObjectItem::Assign(_, value) => value_mentions(value, name),
        ObjectItem::IfBlock(block) => {
            condition_mentions(&block.condition, name)
                || items_mention(&block.then_items, name)
                || block
                    .else_items
                    .as_ref()
                    .is_some_and(|items| items_mention(items, name))
        }
    })
}

fn condition_mentions(condition: &Condition, name: &str) -> bool {
    let (Condition::Equals(path, _)
    | Condition::NotEquals(path, _)
    | Condition::Exists(path)
    | Condition::NotExists(path)) = condition;
    path.split('.').take(2).any(|segment| segment == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(source: &str) -> Findings {
        let source = format!("keybinds:\n  mod \"super\"\nend\n{source}");
        crate::runtime::parse(&RuneConfig::from_str(&source).unwrap())
            .unwrap()
            .1
    }

    fn messages(problems: &[Problem]) -> Vec<String> {
        problems
            .iter()
            .map(|problem| problem.message.clone())
            .collect()
    }

    #[test]
    fn every_bad_value_is_reported_at_once() {
        let findings = check(
            r##"
tiling:
  lock-view flase
end
animations:
  window-open:
    curve "bouncy"
  end
  fullscreen false
end
decorations:
  border:
    size 2.5
    colour-focused "#12345"
  end
end
field:
  gap "20"
  zoom:
    max 2
  end
end
input:
  repeat-rate -4
end
"##,
        );
        let mut errors = messages(&findings.errors);
        errors.sort();
        assert_eq!(
            errors,
            [
                "animations.fullscreen is a block, written `fullscreen:` with its settings and `end`, got false",
                "animations.window-open.curve must be \"linear\", \"ease-in-out-cubic\", \"ease-out-quad\", \"ease-out-cubic\", \"ease-out-expo\", \"elastic\", \"settle\" or four numbers [x1, y1, x2, y2] with both x from 0 to 1, got \"bouncy\"",
                "decorations.border.colour-focused must be a hex colour such as \"#d65d26\", got \"#12345\"",
                "decorations.border.size must be a whole number, got 2.5",
                "field.gap must be a number, got \"20\"",
                "field.zoom.max is not supported; Halley's zoom is always smooth and stops at 100%",
                "input.repeat-rate must be between 0 and 1000",
                "tiling.lock-view must be true or false, got flase",
            ]
        );
    }

    #[test]
    fn unknown_names_warn_and_suggest_the_nearest_setting() {
        let findings = check(
            r##"
decay:
  delay-secnds 900
  sparkles true
end
animation:
  enabled false
end
dock:
  size 4
end
"##,
        );
        assert!(findings.errors.is_empty());
        assert_eq!(
            messages(&findings.warnings),
            [
                "decay.delay-secnds is not a setting; did you mean `decay.delay-seconds`?",
                "decay.sparkles is not a setting, so it does nothing",
                "animation is not a setting; did you mean `animations`?",
                "dock is not a setting, so it does nothing",
            ]
        );
    }

    #[test]
    fn a_number_outside_its_limits_warns_and_uses_the_nearest() {
        let findings = check("field:\n  zoom:\n    min 0.01\n  end\nend\n");
        assert_eq!(
            messages(&findings.warnings),
            ["field.zoom.min must be from 0.05 to 1, got 0.01; using 0.05"]
        );
    }

    #[test]
    fn retired_and_repeated_settings_warn() {
        let findings = check(
            "physics:\n  enabled true\nend\nalt-tab:\n  all-monitors true\n  all-monitors false\nend\nalt-tab:\n  all-monitors false\nend\n",
        );
        assert!(findings.errors.is_empty());
        assert_eq!(
            messages(&findings.warnings),
            [
                "physics is no longer used and can be deleted",
                "alt-tab.all-monitors is set more than once; only the first counts",
                "alt-tab is set more than once; only the first counts",
            ]
        );
    }

    /// The top level is also where users keep their own variables.
    #[test]
    fn a_users_own_variables_are_left_alone() {
        let findings = check(
            r##"
accent "#d65d26"
palette:
  dim "#333333"
end
decorations:
  border:
    colour-focused accent
    colour-unfocused palette.dim
  end
end
"##,
        );
        assert!(findings.errors.is_empty(), "{:?}", findings.errors);
        assert!(findings.warnings.is_empty(), "{:?}", findings.warnings);
    }

    #[test]
    fn a_mistyped_action_warns_and_a_real_command_does_not() {
        let config = RuneConfig::from_str(
            r#"
keybinds:
  mod "super"
  "$var.mod+q" "close-focsed"
  "$var.mod+left" "focus-lft"
  "$var.mod+1" "workspace-11"
  "$var.mod+d" "fuzzel"
  "$var.mod+f" "firefox --new-window"
  "$var.mod+x" "toggle-state"
end
"#,
        )
        .unwrap();
        let (_, findings) = crate::runtime::parse(&config).unwrap();
        assert_eq!(
            messages(&findings.warnings),
            [
                "\"close-focsed\" is not an action, so it runs as a command; did you mean `close-focused`?",
                "\"focus-lft\" is not an action, so it runs as a command; did you mean `focus-left`?",
                "\"workspace-11\" is not an action, so it runs as a command; workspaces go from 1 to 10",
            ]
        );
    }
}
