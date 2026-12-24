use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use crate::{
    BearingsCommand, CaptureMode, CaptureOptions, CaptureOutcome, CaptureTarget, Direction,
    DpmsCommand, Error, ErrorKind, EventStream, EventTopic, HALLEY_API_VERSION, MonitorTarget,
    OutputInfo, Result, ServerInfo, Subscription, TrailDirection, TrailInfo, TrailTarget,
    WindowInfo, WindowMoveDirection, WindowSelector, WorkspaceInfo,
};

#[derive(Clone, Debug, Default)]
pub struct ConnectOptions {
    pub socket_path: Option<PathBuf>,
    pub read_timeout: Option<Duration>,
    pub write_timeout: Option<Duration>,
}

pub struct Client {
    connection: Mutex<halley_ipc::Connection>,
    socket_path: PathBuf,
    server_info: ServerInfo,
}

impl Client {
    pub fn connect() -> Result<Self> {
        Self::connect_with(ConnectOptions::default())
    }

    pub fn connect_to(path: impl AsRef<Path>) -> Result<Self> {
        Self::connect_with(ConnectOptions {
            socket_path: Some(path.as_ref().to_path_buf()),
            ..Default::default()
        })
    }

    pub fn connect_with(options: ConnectOptions) -> Result<Self> {
        let path = match options.socket_path {
            Some(path) => path,
            None => halley_ipc::default_socket_path()
                .map_err(|e| Error::new(ErrorKind::Connection, e.to_string()))?,
        };
        let mut connection = halley_ipc::Connection::connect_to(&path)?;
        connection
            .set_read_timeout(options.read_timeout)
            .map_err(|e| Error::new(ErrorKind::Connection, e.to_string()))?;
        connection
            .set_write_timeout(options.write_timeout)
            .map_err(|e| Error::new(ErrorKind::Connection, e.to_string()))?;
        let response = request_on(
            &mut connection,
            halley_ipc::Request::Hello(halley_ipc::HelloRequest {
                api_version: HALLEY_API_VERSION,
            }),
        )?;
        let halley_ipc::Response::Hello(info) = response else {
            return Err(unexpected("hello", response));
        };
        if info.api_version != HALLEY_API_VERSION {
            return Err(Error::new(
                ErrorKind::VersionMismatch,
                format!(
                    "Halley API version mismatch: client {}, compositor {}",
                    HALLEY_API_VERSION, info.api_version
                ),
            ));
        }
        Ok(Self {
            connection: Mutex::new(connection),
            socket_path: path,
            server_info: ServerInfo {
                compositor_version: info.compositor_version,
                api_version: info.api_version,
                capabilities: info.capabilities,
            },
        })
    }

    pub fn server_info(&self) -> &ServerInfo {
        &self.server_info
    }

    pub fn outputs(&self) -> Result<Vec<OutputInfo>> {
        match self.request(halley_ipc::Request::Outputs)? {
            halley_ipc::Response::Outputs(v) => Ok(v.outputs.into_iter().map(Into::into).collect()),
            other => Err(unexpected("outputs", other)),
        }
    }

    pub fn set_dpms(&self, command: DpmsCommand, output: Option<&str>) -> Result<()> {
        self.ack(halley_ipc::Request::Dpms {
            command: match command {
                DpmsCommand::Off => halley_ipc::DpmsCommand::Off,
                DpmsCommand::On => halley_ipc::DpmsCommand::On,
                DpmsCommand::Toggle => halley_ipc::DpmsCommand::Toggle,
            },
            output: output.map(str::to_owned),
        })
    }

    pub fn windows(&self, output: Option<&str>) -> Result<Vec<WindowInfo>> {
        match self.request(halley_ipc::Request::Window(
            halley_ipc::WindowRequest::List {
                output: output.map(str::to_owned),
            },
        ))? {
            halley_ipc::Response::WindowList(v) => Ok(v
                .outputs
                .into_iter()
                .flat_map(|g| g.windows)
                .map(Into::into)
                .collect()),
            other => Err(unexpected("window list", other)),
        }
    }

    pub fn window_info(
        &self,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<WindowInfo> {
        self.window_query(halley_ipc::WindowRequest::Info {
            selector: selector.map(selector_wire),
            output: output.map(str::to_owned),
        })
    }
    pub fn focus_window(
        &self,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<()> {
        self.ack(halley_ipc::Request::Window(
            halley_ipc::WindowRequest::Focus {
                selector: selector.map(selector_wire),
                output: output.map(str::to_owned),
            },
        ))
    }
    pub fn move_window(
        &self,
        direction: WindowMoveDirection,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<()> {
        self.ack(halley_ipc::Request::Window(
            halley_ipc::WindowRequest::Move {
                direction: match direction {
                    WindowMoveDirection::Left => halley_ipc::WindowMoveDirection::Left,
                    WindowMoveDirection::Right => halley_ipc::WindowMoveDirection::Right,
                    WindowMoveDirection::Up => halley_ipc::WindowMoveDirection::Up,
                    WindowMoveDirection::Down => halley_ipc::WindowMoveDirection::Down,
                },
                selector: selector.map(selector_wire),
                output: output.map(str::to_owned),
            },
        ))
    }
    /// Move by `distance` Field units along one axis. Windows may overlap.
    /// Requires `window-move-distance-v1`; distance must be in `1..=i32::MAX`.
    pub fn move_window_by(
        &self,
        direction: WindowMoveDirection,
        distance: u32,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<()> {
        if distance == 0 || distance > i32::MAX as u32 {
            return Err(Error::new(
                ErrorKind::InvalidRequest,
                "movement distance must be a whole number in 1..=2147483647 Field units",
            ));
        }
        if !self
            .server_info
            .capabilities
            .iter()
            .any(|c| c == "window-move-distance-v1")
        {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "this compositor does not support movement distances; restart Halley after upgrading",
            ));
        }
        self.ack(halley_ipc::Request::Window(
            halley_ipc::WindowRequest::MoveBy {
                direction: match direction {
                    WindowMoveDirection::Left => halley_ipc::WindowMoveDirection::Left,
                    WindowMoveDirection::Right => halley_ipc::WindowMoveDirection::Right,
                    WindowMoveDirection::Up => halley_ipc::WindowMoveDirection::Up,
                    WindowMoveDirection::Down => halley_ipc::WindowMoveDirection::Down,
                },
                distance,
                selector: selector.map(selector_wire),
                output: output.map(str::to_owned),
            },
        ))
    }

    /// Place the window's client top-left at
    /// exact coordinates in its monitor's Field. Requires `window-move-to-v1`.
    pub fn move_window_to(
        &self,
        x: i32,
        y: i32,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<()> {
        if !self
            .server_info
            .capabilities
            .iter()
            .any(|c| c == "window-move-to-v1")
        {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "this compositor does not support exact movement; restart Halley after upgrading",
            ));
        }
        self.ack(halley_ipc::Request::Window(
            halley_ipc::WindowRequest::MoveTo {
                x,
                y,
                selector: selector.map(selector_wire),
                output: output.map(str::to_owned),
            },
        ))
    }

    pub fn close_window(
        &self,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<()> {
        self.ack(halley_ipc::Request::Window(
            halley_ipc::WindowRequest::Close {
                selector: selector.map(selector_wire),
                output: output.map(str::to_owned),
            },
        ))
    }
    pub fn navigate_trail(&self, direction: TrailDirection, output: Option<&str>) -> Result<()> {
        let output = output.map(str::to_owned);
        self.ack(halley_ipc::Request::Trail(match direction {
            TrailDirection::Previous => halley_ipc::TrailRequest::Previous { output },
            TrailDirection::Next => halley_ipc::TrailRequest::Next { output },
        }))
    }

    pub fn trail(&self, output: Option<&str>) -> Result<TrailInfo> {
        match self.request(halley_ipc::Request::Trail(halley_ipc::TrailRequest::List {
            output: output.map(str::to_owned),
        }))? {
            halley_ipc::Response::TrailList(info) => Ok(info.into()),
            other => Err(unexpected("trail list", other)),
        }
    }

    pub fn goto_trail(&self, target: TrailTarget, output: Option<&str>) -> Result<()> {
        let target = match target {
            TrailTarget::Index(index) => halley_ipc::TrailTarget::Index(index),
            TrailTarget::Selector(selector) => {
                halley_ipc::TrailTarget::Selector(selector_wire(selector))
            }
        };
        self.ack(halley_ipc::Request::Trail(halley_ipc::TrailRequest::Goto {
            target,
            output: output.map(str::to_owned),
        }))
    }

    /// The workspaces of one output, or of all of them.
    pub fn workspaces(&self, output: Option<&str>) -> Result<Vec<WorkspaceInfo>> {
        match self.request(halley_ipc::Request::Workspace(
            halley_ipc::WorkspaceRequest::List {
                output: output.map(str::to_owned),
            },
        ))? {
            halley_ipc::Response::Workspaces(v) => Ok(v.into_iter().map(Into::into).collect()),
            other => Err(unexpected("workspaces", other)),
        }
    }

    /// Show a workspace on an output, or on the selected one. Focus stays on
    /// the output that has it.
    pub fn switch_workspace(&self, number: u8, output: Option<&str>) -> Result<()> {
        self.ack(halley_ipc::Request::Workspace(
            halley_ipc::WorkspaceRequest::Switch {
                number,
                output: output.map(str::to_owned),
            },
        ))
    }

    /// Move a window to a workspace of the output it is on.
    pub fn move_window_to_workspace(
        &self,
        number: u8,
        selector: Option<WindowSelector>,
        output: Option<&str>,
    ) -> Result<()> {
        self.ack(halley_ipc::Request::Workspace(
            halley_ipc::WorkspaceRequest::Move {
                number,
                selector: selector.map(selector_wire),
                output: output.map(str::to_owned),
            },
        ))
    }

    pub fn bearings_visible(&self) -> Result<bool> {
        match self.request(halley_ipc::Request::Bearings(
            halley_ipc::BearingsRequest::Status,
        ))? {
            halley_ipc::Response::BearingsStatus(v) => Ok(v.visible),
            other => Err(unexpected("bearings status", other)),
        }
    }
    pub fn set_bearings(&self, command: BearingsCommand) -> Result<()> {
        self.ack(halley_ipc::Request::Bearings(match command {
            BearingsCommand::Show => halley_ipc::BearingsRequest::Show,
            BearingsCommand::Hide => halley_ipc::BearingsRequest::Hide,
            BearingsCommand::Toggle => halley_ipc::BearingsRequest::Toggle,
        }))
    }
    pub fn config_path(&self) -> Result<Option<PathBuf>> {
        match self.request(halley_ipc::Request::ConfigPath)? {
            halley_ipc::Response::ConfigPath(v) => Ok(v.map(PathBuf::from)),
            other => Err(unexpected("config path", other)),
        }
    }
    pub fn reload_config(&self) -> Result<()> {
        self.ack(halley_ipc::Request::ConfigReload)
    }
    /// Capture a target and wait for the saved file or interactive cancellation.
    /// Requires `direct-capture-v1`. Explicit targets skip selection and show the saved preview.
    pub fn capture_target(&self, target: CaptureTarget) -> Result<CaptureOutcome> {
        self.capture_target_with_options(target, CaptureOptions::default())
    }

    /// Capture with optional suppression of the saved notification (`silent-capture-v1`).
    pub fn capture_target_with_options(
        &self,
        target: CaptureTarget,
        options: CaptureOptions,
    ) -> Result<CaptureOutcome> {
        if !self
            .server_info
            .capabilities
            .iter()
            .any(|c| c == "direct-capture-v1")
        {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "this compositor does not support direct capture; restart Halley after upgrading",
            ));
        }
        if options.silent
            && !self
                .server_info
                .capabilities
                .iter()
                .any(|c| c == "silent-capture-v1")
        {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "this compositor does not support silent capture; restart Halley after upgrading",
            ));
        }
        let request = match target {
            CaptureTarget::Menu { output } => halley_ipc::CaptureRequest::Menu { output },
            CaptureTarget::Screen { output } => halley_ipc::CaptureRequest::Screen { output },
            CaptureTarget::Window { window_id } => halley_ipc::CaptureRequest::Window {
                window_id: window_id.get(),
            },
            CaptureTarget::Region { output, rect } => halley_ipc::CaptureRequest::Region {
                output,
                rect: rect.map(|r| halley_ipc::CaptureRect {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                }),
            },
        };
        self.capture_response(if options.silent {
            halley_ipc::Request::CaptureWithOptions {
                target: request,
                silent: true,
            }
        } else {
            halley_ipc::Request::Capture(request)
        })
    }

    /// Compatibility API. Window mode retains its interactive picker.
    pub fn capture(&self, mode: CaptureMode, output: Option<&str>) -> Result<CaptureOutcome> {
        let mode = match mode {
            CaptureMode::Menu => halley_ipc::LocalCaptureMode::Menu,
            CaptureMode::Region => halley_ipc::LocalCaptureMode::Region,
            CaptureMode::Screen => halley_ipc::LocalCaptureMode::Screen,
            CaptureMode::Window => halley_ipc::LocalCaptureMode::Window,
        };
        self.capture_response(halley_ipc::Request::LocalCapture(
            halley_ipc::LocalCaptureRequest {
                mode,
                output: output.map(str::to_owned),
            },
        ))
    }

    fn capture_response(&self, request: halley_ipc::Request) -> Result<CaptureOutcome> {
        match self.request(request)? {
            halley_ipc::Response::Screenshot(halley_ipc::ScreenshotResponse::Saved { path }) => {
                Ok(CaptureOutcome::Saved(path.into()))
            }
            halley_ipc::Response::Screenshot(halley_ipc::ScreenshotResponse::Cancelled) => {
                Ok(CaptureOutcome::Cancelled)
            }
            halley_ipc::Response::Screenshot(halley_ipc::ScreenshotResponse::Failed {
                message,
            }) => Err(Error::new(ErrorKind::Internal, message)),
            other => Err(unexpected("capture", other)),
        }
    }
    pub fn transfer_window(&self, direction: Direction) -> Result<()> {
        self.ack(halley_ipc::Request::Control(
            halley_ipc::ControlRequest::WindowTransfer(direction_wire(direction)),
        ))
    }
    pub fn pan_field(&self, direction: Direction) -> Result<()> {
        self.ack(halley_ipc::Request::Control(
            halley_ipc::ControlRequest::PanField(direction_wire(direction)),
        ))
    }
    pub fn focus_monitor(&self, target: MonitorTarget) -> Result<()> {
        let target = match target {
            MonitorTarget::Direction(direction) => {
                halley_ipc::MonitorFocusTarget::Direction(direction_wire(direction))
            }
            MonitorTarget::Output(output) => halley_ipc::MonitorFocusTarget::Output(output),
        };
        self.ack(halley_ipc::Request::Control(
            halley_ipc::ControlRequest::MonitorFocus(target),
        ))
    }
    pub fn request_quit(&self) -> Result<()> {
        self.ack(halley_ipc::Request::Quit)
    }

    /// Show the one-time Halley basics card again. Manual reopening always
    /// works and does not depend on the first-run dismissal state.
    pub fn show_basics(&self) -> Result<()> {
        self.ack(halley_ipc::Request::Control(
            halley_ipc::ControlRequest::ShowBasics,
        ))
    }

    pub fn subscribe(&self, topics: impl IntoIterator<Item = EventTopic>) -> Result<Subscription> {
        let mut connection = halley_ipc::Connection::connect_to(&self.socket_path)?;
        let topics = topics.into_iter().map(topic_wire).collect();
        let response = request_on(
            &mut connection,
            halley_ipc::Request::Subscribe(halley_ipc::SubscribeRequest {
                api_version: HALLEY_API_VERSION,
                topics,
            }),
        )?;
        let halley_ipc::Response::Subscribed(snapshot) = response else {
            return Err(unexpected("subscription", response));
        };
        let last_sequence = snapshot.sequence;
        Ok(Subscription {
            initial: snapshot.into(),
            events: EventStream {
                connection,
                last_sequence,
            },
        })
    }

    fn window_query(&self, request: halley_ipc::WindowRequest) -> Result<WindowInfo> {
        match self.request(halley_ipc::Request::Window(request))? {
            halley_ipc::Response::WindowInfo(v) => Ok(v.into()),
            other => Err(unexpected("window", other)),
        }
    }
    fn ack(&self, request: halley_ipc::Request) -> Result<()> {
        match self.request(request)? {
            halley_ipc::Response::Ack => Ok(()),
            other => Err(unexpected("acknowledgement", other)),
        }
    }
    fn request(&self, request: halley_ipc::Request) -> Result<halley_ipc::Response> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| Error::new(ErrorKind::Internal, "client connection lock was poisoned"))?;
        request_on(&mut connection, request)
    }
}

fn request_on(
    connection: &mut halley_ipc::Connection,
    request: halley_ipc::Request,
) -> Result<halley_ipc::Response> {
    let envelope = connection.request(&request, &[])?;
    if !envelope.fds.is_empty() {
        return Err(Error::new(
            ErrorKind::Protocol,
            "response carried unexpected file descriptors",
        ));
    }
    match envelope.response {
        halley_ipc::Response::ApiError(error) => Err(error.into()),
        halley_ipc::Response::Error(message) => Err(Error::new(ErrorKind::Internal, message)),
        response => Ok(response),
    }
}

fn unexpected(expected: &str, response: halley_ipc::Response) -> Error {
    Error::new(
        ErrorKind::Protocol,
        format!("expected {expected} response, received {response:?}"),
    )
}
fn selector_wire(v: WindowSelector) -> halley_ipc::WindowSelector {
    match v {
        WindowSelector::Focused => halley_ipc::WindowSelector::Focused,
        WindowSelector::Latest => halley_ipc::WindowSelector::Latest,
        WindowSelector::Id(id) => halley_ipc::WindowSelector::Id(id.get()),
        WindowSelector::Title(s) => halley_ipc::WindowSelector::Title(s),
        WindowSelector::App(s) => halley_ipc::WindowSelector::App(s),
    }
}
fn direction_wire(direction: Direction) -> halley_ipc::ControlDirection {
    match direction {
        Direction::Left => halley_ipc::ControlDirection::Left,
        Direction::Right => halley_ipc::ControlDirection::Right,
        Direction::Up => halley_ipc::ControlDirection::Up,
        Direction::Down => halley_ipc::ControlDirection::Down,
    }
}
fn topic_wire(v: EventTopic) -> halley_ipc::EventTopic {
    match v {
        EventTopic::Outputs => halley_ipc::EventTopic::Outputs,
        EventTopic::Windows => halley_ipc::EventTopic::Windows,
        EventTopic::WindowGeometry => halley_ipc::EventTopic::WindowGeometry,
        EventTopic::Config => halley_ipc::EventTopic::Config,
        EventTopic::Workspaces => halley_ipc::EventTopic::Workspaces,
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;
    use crate::{CaptureRect, WindowId};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_SOCKET: AtomicU64 = AtomicU64::new(0);

    fn mock_client(
        capabilities: &[&str],
        run: impl FnOnce(UnixStream) + Send + 'static,
    ) -> (Client, std::thread::JoinHandle<()>) {
        let path = std::env::temp_dir().join(format!(
            "halley-sdk-capture-{}-{}.sock",
            std::process::id(),
            NEXT_SOCKET.fetch_add(1, Ordering::Relaxed)
        ));
        let listener = UnixListener::bind(&path).unwrap();
        let capabilities = capabilities.iter().map(|c| c.to_string()).collect();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let bytes = halley_ipc::read_frame(&mut stream).unwrap();
            assert!(matches!(
                halley_ipc::decode_request(&bytes).unwrap(),
                halley_ipc::Request::Hello(_)
            ));
            let response = halley_ipc::Response::Hello(halley_ipc::ServerInfo {
                compositor_version: "test".into(),
                api_version: HALLEY_API_VERSION,
                ipc_protocol: halley_ipc::HALLEY_IPC_VERSION,
                capabilities,
            });
            halley_ipc::write_frame(
                &mut stream,
                &halley_ipc::encode_response(&response).unwrap(),
            )
            .unwrap();
            run(stream);
        });
        let client = Client::connect_to(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        (client, server)
    }

    #[test]
    fn unsupported_capture_never_sends_an_unknown_wire_request() {
        use std::io::Read;
        let (client, server) = mock_client(&[], |mut stream| {
            assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        });
        let error = client
            .capture_target(CaptureTarget::Window {
                window_id: WindowId::new(42),
            })
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
        drop(client);
        server.join().unwrap();
    }

    #[test]
    fn exact_movement_is_capability_gated_and_preserves_signed_coordinates() {
        use std::io::Read;
        let (client, server) = mock_client(&[], |mut stream| {
            assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        });
        assert_eq!(
            client
                .move_window_to(-300, 200, None, None)
                .unwrap_err()
                .kind(),
            ErrorKind::Unsupported
        );
        drop(client);
        server.join().unwrap();
        let (client, server) = mock_client(&["window-move-to-v1"], |mut stream| {
            let request =
                halley_ipc::decode_request(&halley_ipc::read_frame(&mut stream).unwrap()).unwrap();
            assert!(
                matches!(request, halley_ipc::Request::Window(halley_ipc::WindowRequest::MoveTo {
                x: -300, y: 200, selector: Some(halley_ipc::WindowSelector::Id(17)), output: Some(ref output),
            }) if output == "DP-2")
            );
            halley_ipc::write_frame(
                &mut stream,
                &halley_ipc::encode_response(&halley_ipc::Response::Ack).unwrap(),
            )
            .unwrap();
        });
        client
            .move_window_to(
                -300,
                200,
                Some(WindowSelector::Id(WindowId::new(17))),
                Some("DP-2"),
            )
            .unwrap();
        server.join().unwrap();
    }

    #[test]
    fn distance_movement_checks_capability_and_input_before_sending() {
        use std::io::Read;
        let (client, server) = mock_client(&[], |mut stream| {
            assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        });
        assert_eq!(
            client
                .move_window_by(WindowMoveDirection::Right, 10, None, None)
                .unwrap_err()
                .kind(),
            ErrorKind::Unsupported
        );
        for distance in [0, i32::MAX as u32 + 1, u32::MAX] {
            assert_eq!(
                client
                    .move_window_by(WindowMoveDirection::Right, distance, None, None)
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidRequest
            );
        }
        drop(client);
        server.join().unwrap();
    }

    #[test]
    fn distance_movement_and_legacy_movement_use_distinct_requests() {
        let (client, server) = mock_client(&["window-move-distance-v1"], |mut stream| {
            for expected in [
                halley_ipc::WindowRequest::MoveBy {
                    direction: halley_ipc::WindowMoveDirection::Up,
                    distance: 10,
                    selector: Some(halley_ipc::WindowSelector::Id(42)),
                    output: Some("DP-1".into()),
                },
                halley_ipc::WindowRequest::Move {
                    direction: halley_ipc::WindowMoveDirection::Left,
                    selector: None,
                    output: None,
                },
            ] {
                let request =
                    halley_ipc::decode_request(&halley_ipc::read_frame(&mut stream).unwrap())
                        .unwrap();
                let halley_ipc::Request::Window(request) = request else {
                    panic!("not a window request")
                };
                assert_eq!(request, expected);
                halley_ipc::write_frame(
                    &mut stream,
                    &halley_ipc::encode_response(&halley_ipc::Response::Ack).unwrap(),
                )
                .unwrap();
            }
        });
        client
            .move_window_by(
                WindowMoveDirection::Up,
                10,
                Some(WindowSelector::Id(WindowId::new(42))),
                Some("DP-1"),
            )
            .unwrap();
        client
            .move_window(WindowMoveDirection::Left, None, None)
            .unwrap();
        drop(client);
        server.join().unwrap();
    }

    #[test]
    fn silent_capture_requires_its_capability_without_sending_an_unknown_request() {
        use std::io::Read;
        let (client, server) = mock_client(&["direct-capture-v1"], |mut stream| {
            assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        });
        assert!(!CaptureOptions::default().silent);
        let error = client
            .capture_target_with_options(
                CaptureTarget::Screen {
                    output: Some("DP-1".into()),
                },
                CaptureOptions { silent: true },
            )
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
        drop(client);
        server.join().unwrap();
    }

    #[test]
    fn capture_preserves_ids_rectangles_completion_and_typed_errors() {
        let (client, server) = mock_client(
            &["direct-capture-v1", "silent-capture-v1"],
            |mut stream| {
                for index in 0..4 {
                    let bytes = halley_ipc::read_frame(&mut stream).unwrap();
                    let request = halley_ipc::decode_request(&bytes).unwrap();
                    let response = match index {
                        0 => {
                            assert!(matches!(
                                request,
                                halley_ipc::Request::Capture(halley_ipc::CaptureRequest::Window {
                                    window_id: 42
                                })
                            ));
                            halley_ipc::Response::Screenshot(
                                halley_ipc::ScreenshotResponse::Saved {
                                    path: "/tmp/captured.png".into(),
                                },
                            )
                        }
                        1 => {
                            assert!(
                                matches!(request, halley_ipc::Request::Capture(halley_ipc::CaptureRequest::Region { output: Some(name), rect: Some(halley_ipc::CaptureRect { x: 10, y: 20, width: 300, height: 400 }) }) if name == "DP-2")
                            );
                            halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                                halley_ipc::ServerErrorKind::InvalidRequest,
                                "outside output",
                            ))
                        }
                        2 => halley_ipc::Response::Screenshot(
                            halley_ipc::ScreenshotResponse::Cancelled,
                        ),
                        _ => {
                            assert!(matches!(
                                request,
                                halley_ipc::Request::CaptureWithOptions {
                                    target: halley_ipc::CaptureRequest::Window { window_id: 42 },
                                    silent: true,
                                }
                            ));
                            halley_ipc::Response::Screenshot(
                                halley_ipc::ScreenshotResponse::Saved {
                                    path: "/tmp/silent.png".into(),
                                },
                            )
                        }
                    };
                    halley_ipc::write_frame(
                        &mut stream,
                        &halley_ipc::encode_response(&response).unwrap(),
                    )
                    .unwrap();
                }
            },
        );
        assert_eq!(
            client
                .capture_target(CaptureTarget::Window {
                    window_id: WindowId::new(42)
                })
                .unwrap(),
            CaptureOutcome::Saved("/tmp/captured.png".into())
        );
        assert_eq!(
            client
                .capture_target(CaptureTarget::Region {
                    output: Some("DP-2".into()),
                    rect: Some(CaptureRect {
                        x: 10,
                        y: 20,
                        width: 300,
                        height: 400
                    })
                })
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidRequest
        );
        assert_eq!(
            client
                .capture_target(CaptureTarget::Screen { output: None })
                .unwrap(),
            CaptureOutcome::Cancelled
        );
        assert_eq!(
            client
                .capture_target_with_options(
                    CaptureTarget::Window {
                        window_id: WindowId::new(42)
                    },
                    CaptureOptions { silent: true }
                )
                .unwrap(),
            CaptureOutcome::Saved("/tmp/silent.png".into())
        );
        server.join().unwrap();
    }
}
