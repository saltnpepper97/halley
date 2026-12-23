//! Numbered workspaces: which one each monitor is showing.
//!
//! Every monitor has the same fixed set, numbered from 1. They always exist;
//! nothing creates, names or deletes one. A window belongs to one workspace on
//! one monitor, and each workspace is its own Field. This module only knows
//! the numbers: windows and cameras are the session's business.

use std::collections::HashMap;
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

/// The workspace each monitor shows. A monitor not seen before shows the
/// first one, and a monitor that goes away is remembered for its return.
#[derive(Clone, Debug)]
pub struct Workspaces {
    count: u8,
    active: HashMap<String, WorkspaceNumber>,
}

impl Workspaces {
    pub fn new(count: u8) -> Self {
        Self {
            count: count.clamp(1, MAX_WORKSPACES),
            active: HashMap::new(),
        }
    }

    pub fn count(&self) -> u8 {
        self.count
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
        WorkspaceNumber(number.0.min(self.count))
    }

    pub fn active(&self, output: &str) -> WorkspaceNumber {
        self.active.get(output).copied().unwrap_or_default()
    }

    /// Show `number` on `output`. `None` when it is already showing or does
    /// not exist.
    pub fn activate(&mut self, output: &str, number: WorkspaceNumber) -> Option<Switch> {
        let from = self.active(output);
        if from == number || !self.contains(number) {
            return None;
        }
        self.active.insert(output.to_string(), number);
        Some(Switch { from, to: number })
    }

    /// Change how many workspaces there are. Callers first move every monitor
    /// off the workspaces that are going away.
    pub fn set_count(&mut self, count: u8) {
        self.count = count.clamp(1, MAX_WORKSPACES);
        for active in self.active.values_mut() {
            active.0 = active.0.min(self.count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(value: u8) -> WorkspaceNumber {
        WorkspaceNumber::new(value).unwrap()
    }

    #[test]
    fn numbers_run_from_one_to_ten() {
        assert_eq!(WorkspaceNumber::new(0), None);
        assert_eq!(WorkspaceNumber::new(11), None);
        assert_eq!(number(10).get(), 10);
        assert_eq!(Workspaces::new(0).count(), 1);
        assert_eq!(Workspaces::new(200).count(), MAX_WORKSPACES);
        assert_eq!(Workspaces::new(3).numbers().count(), 3);
    }

    #[test]
    fn switching_one_monitor_leaves_the_others_alone() {
        let mut workspaces = Workspaces::new(10);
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
        let mut workspaces = Workspaces::new(4);
        assert_eq!(workspaces.activate("DP-1", WorkspaceNumber::FIRST), None);
        assert_eq!(workspaces.activate("DP-1", number(5)), None);
        assert_eq!(workspaces.active("DP-1"), WorkspaceNumber::FIRST);
    }

    #[test]
    fn fewer_workspaces_fall_back_to_the_last_one() {
        let mut workspaces = Workspaces::new(10);
        workspaces.activate("DP-1", number(9));
        assert_eq!(Workspaces::new(4).clamp(number(9)), number(4));
        workspaces.set_count(4);
        assert_eq!(workspaces.active("DP-1"), number(4));
    }
}
