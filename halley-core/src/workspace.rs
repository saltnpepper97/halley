//! Numbered workspaces: which one each monitor is showing.
//!
//! Every monitor has its own fixed set, numbered from 1. They always exist;
//! nothing creates or deletes one while Halley runs. A [`Layout`] says how many
//! a monitor has and what they are called; a name is only a label for a number.
//! A window belongs to one workspace on one monitor, and each workspace is its
//! own Field. Windows and cameras are the session's business.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

/// The most workspaces a monitor can have: one per digit key.
pub const MAX_WORKSPACES: u8 = 10;

/// A workspace's number on its monitor, from 1 to [`MAX_WORKSPACES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceNumber(u8);

impl WorkspaceNumber {
    pub const FIRST: Self = Self(1);

    pub fn new(number: u8) -> Option<Self> {
        (1..=MAX_WORKSPACES)
            .contains(&number)
            .then_some(Self(number))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for WorkspaceNumber {
    fn default() -> Self {
        Self::FIRST
    }
}

impl fmt::Display for WorkspaceNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A change of the workspace a monitor shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch {
    pub from: WorkspaceNumber,
    pub to: WorkspaceNumber,
}

/// A workspace as the user refers to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceTarget {
    Number(WorkspaceNumber),
    Name(String),
}

impl fmt::Display for WorkspaceTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => number.fmt(f),
            Self::Name(name) => write!(f, "{name:?}"),
        }
    }
}

/// How many workspaces a monitor has, and what they are called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    count: u8,
    /// In order from the first workspace. One left out or empty has no name.
    names: Vec<String>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(MAX_WORKSPACES, Vec::new())
    }
}

impl Layout {
    pub fn new(count: u8, names: Vec<String>) -> Self {
        Self {
            count: count.clamp(1, MAX_WORKSPACES),
            names,
        }
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn numbers(&self) -> impl Iterator<Item = WorkspaceNumber> + use<> {
        (1..=self.count).map(WorkspaceNumber)
    }

    pub fn last(&self) -> WorkspaceNumber {
        WorkspaceNumber(self.count)
    }

    pub fn contains(&self, number: WorkspaceNumber) -> bool {
        number.0 <= self.count
    }

    /// `number`, or the last workspace when there are fewer than that.
    pub fn clamp(&self, number: WorkspaceNumber) -> WorkspaceNumber {
        number.min(self.last())
    }

    pub fn name(&self, number: WorkspaceNumber) -> Option<&str> {
        self.names
            .get(usize::from(number.0) - 1)
            .map(String::as_str)
            .filter(|name| !name.is_empty())
    }

    /// What to call a workspace on screen: its name, or else its number.
    pub fn label(&self, number: WorkspaceNumber) -> String {
        self.name(number)
            .map_or_else(|| number.to_string(), str::to_string)
    }

    /// The workspace `target` stands for here, if there is one. Names match
    /// whatever their capitals.
    pub fn find(&self, target: &WorkspaceTarget) -> Option<WorkspaceNumber> {
        match target {
            WorkspaceTarget::Number(number) => {
                Some(*number).filter(|number| self.contains(*number))
            }
            WorkspaceTarget::Name(wanted) => self.numbers().find(|number| {
                self.name(*number)
                    .is_some_and(|name| same_name(name, wanted))
            }),
        }
    }
}

/// Whether two workspace names are the same to the user.
pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The layout of every monitor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layouts {
    /// For monitors without their own.
    pub common: Layout,
    pub outputs: BTreeMap<String, Layout>,
}

impl Layouts {
    pub fn on(&self, output: &str) -> &Layout {
        self.outputs.get(output).unwrap_or(&self.common)
    }

    pub fn all(&self) -> impl Iterator<Item = &Layout> {
        std::iter::once(&self.common).chain(self.outputs.values())
    }
}

/// The workspace each monitor shows. A monitor not seen before shows the
/// first one, and a monitor that goes away is remembered for its return.
#[derive(Clone, Debug)]
pub struct Workspaces {
    layouts: Layouts,
    active: HashMap<String, WorkspaceNumber>,
    /// The one each monitor showed before that.
    previous: HashMap<String, WorkspaceNumber>,
}

impl Workspaces {
    pub fn new(layouts: Layouts) -> Self {
        Self {
            layouts,
            active: HashMap::new(),
            previous: HashMap::new(),
        }
    }

    pub fn layouts(&self) -> &Layouts {
        &self.layouts
    }

    /// The workspaces of one monitor.
    pub fn on(&self, output: &str) -> &Layout {
        self.layouts.on(output)
    }

    pub fn active(&self, output: &str) -> WorkspaceNumber {
        self.active.get(output).copied().unwrap_or_default()
    }

    /// The workspace a monitor showed before this one, if it still exists.
    pub fn previous(&self, output: &str) -> Option<WorkspaceNumber> {
        let previous = *self.previous.get(output)?;
        (self.on(output).contains(previous) && previous != self.active(output)).then_some(previous)
    }

    /// Show `number` on `output`. `None` when it is already showing or does
    /// not exist.
    pub fn activate(&mut self, output: &str, number: WorkspaceNumber) -> Option<Switch> {
        let from = self.active(output);
        if from == number || !self.on(output).contains(number) {
            return None;
        }
        self.active.insert(output.to_string(), number);
        self.previous.insert(output.to_string(), from);
        Some(Switch { from, to: number })
    }

    /// Change which workspaces there are. Callers first move every monitor
    /// off the workspaces that are going away.
    pub fn set_layouts(&mut self, layouts: Layouts) {
        self.layouts = layouts;
        for (output, active) in &mut self.active {
            *active = self.layouts.on(output).clamp(*active);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(value: u8) -> WorkspaceNumber {
        WorkspaceNumber::new(value).unwrap()
    }

    fn counted(count: u8) -> Workspaces {
        Workspaces::new(Layouts {
            common: Layout::new(count, Vec::new()),
            outputs: BTreeMap::new(),
        })
    }

    #[test]
    fn numbers_run_from_one_to_ten() {
        assert_eq!(WorkspaceNumber::new(0), None);
        assert_eq!(WorkspaceNumber::new(11), None);
        assert_eq!(number(10).get(), 10);
        assert_eq!(Layout::new(0, Vec::new()).count(), 1);
        assert_eq!(Layout::new(200, Vec::new()).count(), MAX_WORKSPACES);
        assert_eq!(Layout::new(3, Vec::new()).numbers().count(), 3);
    }

    #[test]
    fn switching_one_monitor_leaves_the_others_alone() {
        let mut workspaces = counted(10);
        assert_eq!(
            workspaces.activate("DP-1", number(4)),
            Some(Switch {
                from: WorkspaceNumber::FIRST,
                to: number(4)
            })
        );
        assert_eq!(workspaces.active("DP-1"), number(4));
        assert_eq!(workspaces.active("DP-2"), WorkspaceNumber::FIRST);
    }

    #[test]
    fn switching_to_the_showing_or_a_missing_workspace_does_nothing() {
        let mut workspaces = counted(4);
        assert_eq!(workspaces.activate("DP-1", WorkspaceNumber::FIRST), None);
        assert_eq!(workspaces.activate("DP-1", number(5)), None);
        assert_eq!(workspaces.active("DP-1"), WorkspaceNumber::FIRST);
    }

    #[test]
    fn every_monitor_knows_the_workspace_before() {
        let mut workspaces = counted(5);
        assert_eq!(workspaces.previous("DP-1"), None);
        workspaces.activate("DP-1", number(5));
        workspaces.activate("DP-1", number(3));
        workspaces.activate("DP-1", number(3));
        assert_eq!(workspaces.previous("DP-1"), Some(number(5)));
        assert_eq!(workspaces.previous("DP-2"), None);
        workspaces.set_layouts(Layouts {
            common: Layout::new(4, Vec::new()),
            outputs: BTreeMap::new(),
        });
        assert_eq!(workspaces.previous("DP-1"), None, "it is gone");
    }

    #[test]
    fn fewer_workspaces_leave_every_monitor_on_one_that_exists() {
        let mut workspaces = counted(10);
        workspaces.activate("DP-1", number(9));
        workspaces.activate("DP-2", number(9));
        workspaces.set_layouts(Layouts {
            common: Layout::new(4, Vec::new()),
            outputs: [("DP-2".to_string(), Layout::new(2, Vec::new()))].into(),
        });
        assert_eq!(workspaces.active("DP-1"), number(4));
        assert_eq!(workspaces.active("DP-2"), number(2));
        assert_eq!(workspaces.activate("DP-2", number(3)), None);
        assert!(workspaces.activate("DP-1", number(3)).is_some());
    }

    #[test]
    fn a_name_is_a_label_for_a_number() {
        let layout = Layout::new(3, ["Web", "", "chat", "beyond"].map(String::from).to_vec());
        let named = |name: &str| layout.find(&WorkspaceTarget::Name(name.into()));
        assert_eq!(named("web"), Some(number(1)));
        assert_eq!(named("chat"), Some(number(3)));
        assert_eq!(named(""), None);
        assert_eq!(named("beyond"), None, "there is no fourth workspace");
        assert_eq!(
            layout.find(&WorkspaceTarget::Number(number(2))),
            Some(number(2))
        );
        assert_eq!(layout.find(&WorkspaceTarget::Number(number(4))), None);
        assert_eq!(layout.label(number(1)), "Web");
        assert_eq!(layout.label(number(2)), "2");
    }
}
