use super::{
    Error, ErrorKind, OutputInfo, OverviewInfo, Result, ScreenInfo, Snapshot, WindowId, WindowInfo,
    WorkspaceInfo,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventTopic {
    Outputs,
    Windows,
    WindowGeometry,
    Config,
    Workspaces,
    Screen,
    Overview,
}

/// One change, as `halleyctl events` prints it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    OutputAdded {
        sequence: u64,
        output: OutputInfo,
    },
    OutputChanged {
        sequence: u64,
        output: OutputInfo,
    },
    OutputRemoved {
        sequence: u64,
        name: String,
    },
    WindowAdded {
        sequence: u64,
        window: WindowInfo,
    },
    WindowChanged {
        sequence: u64,
        window: WindowInfo,
    },
    WindowGeometryChanged {
        sequence: u64,
        id: WindowId,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    WindowRemoved {
        sequence: u64,
        id: WindowId,
    },
    ConfigReloaded {
        sequence: u64,
        accepted: bool,
    },
    /// Every workspace after a switch, or after a window came, went, or asked
    /// for attention.
    WorkspacesChanged {
        sequence: u64,
        workspaces: Vec<WorkspaceInfo>,
    },
    /// The view of a monitor or a window on it moved, as one.
    ScreenChanged {
        sequence: u64,
        screen: ScreenInfo,
    },
    /// The overview of a monitor set off somewhere or came to rest.
    OverviewChanged {
        sequence: u64,
        overview: OverviewInfo,
    },
}

impl Event {
    pub fn sequence(&self) -> u64 {
        match self {
            Self::OutputAdded { sequence, .. }
            | Self::OutputChanged { sequence, .. }
            | Self::OutputRemoved { sequence, .. }
            | Self::WindowAdded { sequence, .. }
            | Self::WindowChanged { sequence, .. }
            | Self::WindowGeometryChanged { sequence, .. }
            | Self::WindowRemoved { sequence, .. }
            | Self::ConfigReloaded { sequence, .. }
            | Self::WorkspacesChanged { sequence, .. }
            | Self::ScreenChanged { sequence, .. }
            | Self::OverviewChanged { sequence, .. } => *sequence,
        }
    }
}

pub struct Subscription {
    pub initial: Snapshot,
    pub events: EventStream,
}

pub struct EventStream {
    pub(crate) connection: halley_ipc::Connection,
    pub(crate) last_sequence: u64,
}

impl EventStream {
    pub fn next_event(&mut self) -> Result<Event> {
        let envelope = self.connection.receive()?;
        if !envelope.fds.is_empty() {
            return Err(Error::new(
                ErrorKind::Protocol,
                "event carried unexpected file descriptors",
            ));
        }
        let halley_ipc::Response::Event(event) = envelope.response else {
            return Err(Error::new(ErrorKind::Protocol, "expected an event frame"));
        };
        let event = convert_event(event);
        let sequence = event.sequence();
        if sequence != self.last_sequence.saturating_add(1) {
            return Err(Error::new(
                ErrorKind::Protocol,
                format!(
                    "event sequence gap: expected {}, received {sequence}; reconnect for a fresh snapshot",
                    self.last_sequence.saturating_add(1)
                ),
            ));
        }
        self.last_sequence = sequence;
        Ok(event)
    }
}

fn convert_event(v: halley_ipc::ApiEvent) -> Event {
    match v {
        halley_ipc::ApiEvent::OutputAdded { sequence, output } => Event::OutputAdded {
            sequence,
            output: output.into(),
        },
        halley_ipc::ApiEvent::OutputChanged { sequence, output } => Event::OutputChanged {
            sequence,
            output: output.into(),
        },
        halley_ipc::ApiEvent::OutputRemoved { sequence, name } => {
            Event::OutputRemoved { sequence, name }
        }
        halley_ipc::ApiEvent::WindowAdded { sequence, window } => Event::WindowAdded {
            sequence,
            window: window.into(),
        },
        halley_ipc::ApiEvent::WindowChanged { sequence, window } => Event::WindowChanged {
            sequence,
            window: window.into(),
        },
        halley_ipc::ApiEvent::WindowGeometryChanged {
            sequence,
            id,
            pos_x,
            pos_y,
            width,
            height,
        } => Event::WindowGeometryChanged {
            sequence,
            id: WindowId::new(id),
            x: pos_x,
            y: pos_y,
            width,
            height,
        },
        halley_ipc::ApiEvent::WindowRemoved { sequence, id } => Event::WindowRemoved {
            sequence,
            id: WindowId::new(id),
        },
        halley_ipc::ApiEvent::ConfigReloaded { sequence, accepted } => {
            Event::ConfigReloaded { sequence, accepted }
        }
        halley_ipc::ApiEvent::WorkspacesChanged {
            sequence,
            workspaces,
        } => Event::WorkspacesChanged {
            sequence,
            workspaces: workspaces.into_iter().map(Into::into).collect(),
        },
        halley_ipc::ApiEvent::ScreenChanged { sequence, screen } => Event::ScreenChanged {
            sequence,
            screen: screen.into(),
        },
        halley_ipc::ApiEvent::OverviewChanged { sequence, overview } => Event::OverviewChanged {
            sequence,
            overview: overview.into(),
        },
    }
}
