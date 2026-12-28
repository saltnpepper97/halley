use smithay::wayland::seat::WaylandFocus;
use std::cell::RefCell;
use std::collections::HashSet;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use calloop::channel::{Event, Sender, channel};
use calloop::generic::Generic;
use calloop::{Interest, LoopHandle, Mode as CalloopMode, PostAction};
use smithay::output::Mode as OutputMode;

const MAX_REQUEST_FDS: usize = 32;
const MAX_CLIENTS: usize = 64;
const FRAME_TIMEOUT: Duration = Duration::from_secs(30);
const REPLY_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Default)]
struct ConnectionLimit(Arc<AtomicUsize>);
struct ConnectionSlot(Arc<AtomicUsize>);
impl ConnectionLimit {
    fn acquire(&self) -> Option<ConnectionSlot> {
        self.0
            .try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                (count < MAX_CLIENTS).then_some(count + 1)
            })
            .ok()
            .map(|_| ConnectionSlot(self.0.clone()))
    }
}
impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

enum ClientEvent {
    Request(RequestEnvelope),
    Closed(u64),
}
struct ClientLifetime {
    id: u64,
    events: Sender<ClientEvent>,
    _slot: ConnectionSlot,
}
impl Drop for ClientLifetime {
    fn drop(&mut self) {
        let _ = self.events.send(ClientEvent::Closed(self.id));
    }
}

fn peer_closed(stream: &UnixStream) -> bool {
    let mut fd = libc::pollfd {
        fd: stream.as_raw_fd(),
        events: libc::POLLRDHUP,
        revents: 0,
    };
    (unsafe { libc::poll(&mut fd, 1, 0) }) > 0
        && fd.revents & (libc::POLLHUP | libc::POLLRDHUP | libc::POLLERR | libc::POLLNVAL) != 0
}

fn wait_reply<T>(
    receiver: &mpsc::Receiver<T>,
    stream: &UnixStream,
    deadline: Option<Instant>,
) -> Option<T> {
    loop {
        if peer_closed(stream) || deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return None;
        }
        match receiver.recv_timeout(Duration::from_secs(1)) {
            Ok(reply) => return Some(reply),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

/// Backend-agnostic access to real per-output info, mirroring `Renderable`'s
/// existing shape (one small trait, implemented once per backend) rather
/// than threading backend-specific types through the IPC layer.
pub trait OutputInfoSource {
    /// Every connected output. Which one is in use is not for a backend to say.
    fn output_info(&self) -> Vec<halley_ipc::OutputInfo>;
}

/// Shared by both backends' `OutputInfoSource` impls - keeps Smithay's
/// millihertz refresh representation intact on the wire.
pub fn mode_info(mode: OutputMode, preferred: bool) -> halley_ipc::ModeInfo {
    halley_ipc::ModeInfo {
        width: mode.size.w,
        height: mode.size.h,
        refresh_millihz: mode.refresh,
        preferred,
    }
}

pub fn vrr_str(vrr: halley_config::Vrr) -> &'static str {
    match vrr {
        halley_config::Vrr::Off => "off",
        halley_config::Vrr::On => "on",
        halley_config::Vrr::Auto => "auto",
    }
}

fn version_info() -> halley_ipc::VersionInfo {
    halley_ipc::VersionInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        ipc_protocol: halley_ipc::HALLEY_IPC_VERSION,
    }
}

struct ReplyFrame {
    response: halley_ipc::Response,
    fds: Vec<OwnedFd>,
    stream: Option<mpsc::Receiver<halley_ipc::Response>>,
}

/// The reply half of one IPC request. It is deliberately consumed by
/// `send`, making double replies impossible while allowing a user-driven
/// operation to retain it until selection completes.
pub struct ReplySender(mpsc::SyncSender<ReplyFrame>);

impl ReplySender {
    pub fn send(
        self,
        response: halley_ipc::Response,
        fds: Vec<OwnedFd>,
    ) -> Result<(), Box<halley_ipc::Response>> {
        self.0
            .send(ReplyFrame {
                response,
                fds,
                stream: None,
            })
            .map_err(|err| Box::new(err.0.response))
    }

    /// Agree, and keep the connection for as long as the other end of `stream` lives.
    fn hold(self, stream: mpsc::Receiver<halley_ipc::Response>) {
        let _ = self.0.send(ReplyFrame {
            response: halley_ipc::Response::Ack,
            fds: Vec::new(),
            stream: Some(stream),
        });
    }

    pub fn subscribe(
        self,
        snapshot: halley_ipc::StateSnapshot,
        stream: mpsc::Receiver<halley_ipc::Response>,
    ) -> Result<(), Box<halley_ipc::Response>> {
        self.0
            .send(ReplyFrame {
                response: halley_ipc::Response::Subscribed(snapshot),
                fds: Vec::new(),
                stream: Some(stream),
            })
            .map_err(|err| Box::new(err.0.response))
    }
}

/// One request delivered on the compositor thread.
pub struct RequestEnvelope {
    pub client_id: u64,
    pub request: halley_ipc::Request,
    pub fds: Vec<OwnedFd>,
    pub reply: ReplySender,
}

fn client_worker(stream: UnixStream, lifetime: ClientLifetime) {
    if stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .is_err()
    {
        return;
    }
    let requests = &lifetime.events;
    loop {
        let (bytes, fds) = match halley_ipc::read_frame_with_fds_timeout(
            &stream,
            MAX_REQUEST_FDS,
            FRAME_TIMEOUT,
        ) {
            Ok(frame) => frame,
            Err(halley_ipc::CodecError::Io(err))
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::UnexpectedEof
                        | std::io::ErrorKind::ConnectionReset
                        | std::io::ErrorKind::BrokenPipe
                ) =>
            {
                break;
            }
            Err(err) => {
                tracing::warn!("ipc: failed to read request: {err}");
                break;
            }
        };
        let request = match halley_ipc::decode_request(&bytes) {
            Ok(request) => request,
            Err(err) => {
                if write_response(
                    &stream,
                    ReplyFrame {
                        response: halley_ipc::Response::Error(err.to_string()),
                        fds: Vec::new(),
                        stream: None,
                    },
                )
                .is_err()
                {
                    break;
                }
                continue;
            }
        };

        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        if requests
            .send(ClientEvent::Request(RequestEnvelope {
                client_id: lifetime.id,
                request,
                fds,
                reply: ReplySender(reply_tx),
            }))
            .is_err()
        {
            break;
        }
        let Some(reply) = wait_reply(&reply_rx, &stream, Some(Instant::now() + REPLY_TIMEOUT))
        else {
            break;
        };
        let mut reply = reply;
        let event_stream = reply.stream.take();
        if let Err(err) = write_response(&stream, reply) {
            tracing::warn!("ipc: failed to write response: {err}");
            break;
        }
        if let Some(event_stream) = event_stream {
            while let Some(response) = wait_reply(&event_stream, &stream, None) {
                if write_response(
                    &stream,
                    ReplyFrame {
                        response,
                        fds: Vec::new(),
                        stream: None,
                    },
                )
                .is_err()
                {
                    break;
                }
            }
            break;
        }
    }
}

fn write_response(stream: &UnixStream, reply: ReplyFrame) -> Result<(), halley_ipc::CodecError> {
    let bytes = halley_ipc::encode_response(&reply.response)?;
    let fds = reply.fds.iter().map(AsRawFd::as_raw_fd).collect::<Vec<_>>();
    halley_ipc::write_frame_with_fds(stream, &bytes, &fds)
}

struct ApiSubscriber {
    client_id: u64,
    topics: HashSet<halley_ipc::EventTopic>,
    sender: mpsc::SyncSender<halley_ipc::Response>,
    sequence: u64,
}

#[derive(Default)]
pub struct ApiSubscriptions {
    previous: Option<halley_ipc::StateSnapshot>,
    overviews: Vec<halley_ipc::OverviewInfo>,
    subscribers: Vec<ApiSubscriber>,
}

impl ApiSubscriptions {
    pub fn disconnect(&mut self, client_id: u64) {
        self.subscribers
            .retain(|subscriber| subscriber.client_id != client_id);
    }
    fn subscribe(
        &mut self,
        client_id: u64,
        topics: Vec<halley_ipc::EventTopic>,
        snapshot: halley_ipc::StateSnapshot,
        overviews: Vec<halley_ipc::OverviewInfo>,
    ) -> mpsc::Receiver<halley_ipc::Response> {
        self.previous = Some(snapshot);
        self.overviews = overviews;
        let (sender, receiver) = mpsc::sync_channel(256);
        let mut subscriber = ApiSubscriber {
            client_id,
            topics: topics.into_iter().collect(),
            sender,
            sequence: 0,
        };
        // Not in the snapshot, which older clients could no longer read.
        if subscriber
            .topics
            .contains(&halley_ipc::EventTopic::Overview)
        {
            for overview in &self.overviews {
                subscriber.sequence += 1;
                let _ = subscriber.sender.try_send(halley_ipc::Response::Event(
                    halley_ipc::ApiEvent::OverviewChanged {
                        sequence: subscriber.sequence,
                        overview: overview.clone(),
                    },
                ));
            }
        }
        self.subscribers.push(subscriber);
        receiver
    }

    fn publish(
        &mut self,
        snapshot: halley_ipc::StateSnapshot,
        overviews: Vec<halley_ipc::OverviewInfo>,
    ) {
        let Some(previous) = self.previous.replace(snapshot.clone()) else {
            return;
        };
        let mut changes = api_changes(&previous, &snapshot);
        for overview in &overviews {
            if !self.overviews.contains(overview) {
                changes.push((
                    halley_ipc::EventTopic::Overview,
                    halley_ipc::ApiEvent::OverviewChanged {
                        sequence: 0,
                        overview: overview.clone(),
                    },
                ));
            }
        }
        self.overviews = overviews;
        self.subscribers.retain_mut(|subscriber| {
            for (topic, event) in &changes {
                if !subscriber.topics.contains(topic) {
                    continue;
                }
                subscriber.sequence = subscriber.sequence.saturating_add(1);
                let response = halley_ipc::Response::Event(event_with_sequence(
                    event.clone(),
                    subscriber.sequence,
                ));
                if subscriber.sender.try_send(response).is_err() {
                    return false;
                }
            }
            true
        });
    }

    fn publish_event(&mut self, topic: halley_ipc::EventTopic, event: halley_ipc::ApiEvent) {
        self.subscribers.retain_mut(|subscriber| {
            if !subscriber.topics.contains(&topic) {
                return true;
            }
            subscriber.sequence = subscriber.sequence.saturating_add(1);
            subscriber
                .sender
                .try_send(halley_ipc::Response::Event(event_with_sequence(
                    event.clone(),
                    subscriber.sequence,
                )))
                .is_ok()
        });
    }
}

fn event_with_sequence(event: halley_ipc::ApiEvent, sequence: u64) -> halley_ipc::ApiEvent {
    use halley_ipc::ApiEvent;
    match event {
        ApiEvent::OutputAdded { output, .. } => ApiEvent::OutputAdded { sequence, output },
        ApiEvent::OutputChanged { output, .. } => ApiEvent::OutputChanged { sequence, output },
        ApiEvent::OutputRemoved { name, .. } => ApiEvent::OutputRemoved { sequence, name },
        ApiEvent::WindowAdded { window, .. } => ApiEvent::WindowAdded { sequence, window },
        ApiEvent::WindowChanged { window, .. } => ApiEvent::WindowChanged { sequence, window },
        ApiEvent::WindowGeometryChanged {
            id,
            pos_x,
            pos_y,
            width,
            height,
            ..
        } => ApiEvent::WindowGeometryChanged {
            sequence,
            id,
            pos_x,
            pos_y,
            width,
            height,
        },
        ApiEvent::WindowRemoved { id, .. } => ApiEvent::WindowRemoved { sequence, id },
        ApiEvent::ConfigReloaded { accepted, .. } => {
            ApiEvent::ConfigReloaded { sequence, accepted }
        }
        ApiEvent::WorkspacesChanged { workspaces, .. } => ApiEvent::WorkspacesChanged {
            sequence,
            workspaces,
        },
        ApiEvent::ScreenChanged { screen, .. } => ApiEvent::ScreenChanged { sequence, screen },
        ApiEvent::OverviewChanged { overview, .. } => {
            ApiEvent::OverviewChanged { sequence, overview }
        }
    }
}

fn api_changes(
    before: &halley_ipc::StateSnapshot,
    after: &halley_ipc::StateSnapshot,
) -> Vec<(halley_ipc::EventTopic, halley_ipc::ApiEvent)> {
    use halley_ipc::{ApiEvent as E, EventTopic as T};
    let mut changes = Vec::new();
    diff_by_key(
        &before.outputs,
        &after.outputs,
        |v| v.name.clone(),
        |output| E::OutputAdded {
            sequence: 0,
            output,
        },
        |output| E::OutputChanged {
            sequence: 0,
            output,
        },
        |name| E::OutputRemoved { sequence: 0, name },
        T::Outputs,
        &mut changes,
    );

    let before_windows = before
        .windows
        .iter()
        .map(|v| (v.id, v))
        .collect::<std::collections::HashMap<_, _>>();
    let after_windows = after
        .windows
        .iter()
        .map(|v| (v.id, v))
        .collect::<std::collections::HashMap<_, _>>();
    for (&id, window) in &after_windows {
        match before_windows.get(&id) {
            None => changes.push((
                T::Windows,
                E::WindowAdded {
                    sequence: 0,
                    window: (*window).clone(),
                },
            )),
            Some(old) => {
                if window_semantics_changed(old, window) {
                    changes.push((
                        T::Windows,
                        E::WindowChanged {
                            sequence: 0,
                            window: (*window).clone(),
                        },
                    ));
                }
                if old.pos_x != window.pos_x
                    || old.pos_y != window.pos_y
                    || old.width != window.width
                    || old.height != window.height
                {
                    changes.push((
                        T::WindowGeometry,
                        E::WindowGeometryChanged {
                            sequence: 0,
                            id,
                            pos_x: window.pos_x,
                            pos_y: window.pos_y,
                            width: window.width,
                            height: window.height,
                        },
                    ));
                }
            }
        }
    }
    for &id in before_windows.keys() {
        if !after_windows.contains_key(&id) {
            changes.push((T::Windows, E::WindowRemoved { sequence: 0, id }));
        }
    }
    if before.workspaces != after.workspaces {
        changes.push((
            T::Workspaces,
            E::WorkspacesChanged {
                sequence: 0,
                workspaces: after.workspaces.clone(),
            },
        ));
    }
    for screen in &after.screens {
        if !before.screens.contains(screen) {
            changes.push((
                T::Screen,
                E::ScreenChanged {
                    sequence: 0,
                    screen: screen.clone(),
                },
            ));
        }
    }
    changes
}

#[allow(clippy::too_many_arguments)]
fn diff_by_key<T, K>(
    before: &[T],
    after: &[T],
    key: impl Fn(&T) -> K,
    added: impl Fn(T) -> halley_ipc::ApiEvent,
    changed: impl Fn(T) -> halley_ipc::ApiEvent,
    removed: impl Fn(K) -> halley_ipc::ApiEvent,
    topic: halley_ipc::EventTopic,
    output: &mut Vec<(halley_ipc::EventTopic, halley_ipc::ApiEvent)>,
) where
    T: Clone + PartialEq,
    K: Clone + Eq + std::hash::Hash,
{
    let before = before
        .iter()
        .map(|v| (key(v), v))
        .collect::<std::collections::HashMap<_, _>>();
    let after = after
        .iter()
        .map(|v| (key(v), v))
        .collect::<std::collections::HashMap<_, _>>();
    for (id, value) in &after {
        match before.get(id) {
            None => output.push((topic, added((*value).clone()))),
            Some(old) if *old != *value => output.push((topic, changed((*value).clone()))),
            _ => {}
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            output.push((topic, removed(id.clone())));
        }
    }
}

fn window_semantics_changed(a: &halley_ipc::WindowInfo, b: &halley_ipc::WindowInfo) -> bool {
    let mut a = a.clone();
    let mut b = b.clone();
    (a.pos_x, a.pos_y, a.width, a.height) = (0.0, 0.0, 0.0, 0.0);
    (b.pos_x, b.pos_y, b.width, b.height) = (0.0, 0.0, 0.0, 0.0);
    (a.screen, b.screen) = (None, None);
    a != b
}

/// If a socket file already exists at `path`, checks whether it's actually
/// live (another halley IPC listener still holds it) or stale (the process
/// that created it is gone) - refuses to start in the former case, removes
/// the file and proceeds in the latter. Mirrors old halley's own
/// stale-socket handling.
fn remove_stale_socket(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    match UnixStream::connect(path) {
        Ok(_) => Err(std::io::Error::other(
            "another halley IPC listener is already active on this socket",
        )),
        Err(_) => std::fs::remove_file(path),
    }
}

/// Binds the IPC socket and routes decoded requests onto the compositor
/// loop. Socket I/O waits on per-connection workers, so a deferred portal
/// reply never blocks rendering or input dispatch.
pub fn init_ipc_listener<App: 'static>(
    loop_handle: &LoopHandle<'_, App>,
    handler: impl Fn(&mut App, RequestEnvelope) + 'static,
    disconnected: impl Fn(&mut App, u64) + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = halley_ipc::ensure_runtime_dir()?.join("halley.sock");
    remove_stale_socket(&path)?;

    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;

    let (request_tx, request_rx) = channel();
    loop_handle.insert_source(request_rx, move |event, _, app| match event {
        Event::Msg(ClientEvent::Request(request)) => handler(app, request),
        Event::Msg(ClientEvent::Closed(id)) => disconnected(app, id),
        Event::Closed => {}
    })?;

    let limit = ConnectionLimit::default();
    loop_handle.insert_source(
        Generic::new(listener, Interest::READ, CalloopMode::Level),
        move |_, listener, _app| {
            // Yield to rendering even during a connection flood.
            for _ in 0..32 {
                match listener.accept() {
                    Ok((stream, _addr)) => {
                        let Some(slot) = limit.acquire() else {
                            continue;
                        };
                        static NEXT_CLIENT: AtomicU64 = AtomicU64::new(1);
                        let lifetime = ClientLifetime {
                            id: NEXT_CLIENT.fetch_add(1, Ordering::Relaxed),
                            events: request_tx.clone(),
                            _slot: slot,
                        };
                        if let Err(err) = std::thread::Builder::new()
                            .name("halley-ipc-client".to_string())
                            .spawn(move || client_worker(stream, lifetime))
                        {
                            tracing::error!("ipc: failed to start client worker: {err}");
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(err) => {
                        tracing::error!("ipc: accept failed: {err}");
                        break;
                    }
                }
            }
            Ok(PostAction::Continue)
        },
    )?;

    Ok(())
}

pub fn handle_request<D: crate::session::SessionDriver>(
    app: &mut crate::session::Session<D>,
    request: RequestEnvelope,
) {
    let RequestEnvelope {
        client_id,
        request,
        fds,
        reply,
    } = request;
    let accepts_descriptors = matches!(
        request,
        halley_ipc::Request::RegisterDmabuf(_) | halley_ipc::Request::CaptureFrame(_)
    );
    if !accepts_descriptors && !fds.is_empty() {
        let _ = reply.send(
            halley_ipc::Response::Error("request included unexpected descriptors".to_string()),
            Vec::new(),
        );
        return;
    }
    if let halley_ipc::Request::Subscribe(subscription) = &request {
        if subscription.api_version != halley_ipc::HALLEY_API_VERSION {
            let _ = reply.send(
                halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                    halley_ipc::ServerErrorKind::VersionMismatch,
                    format!("unsupported API version {}", subscription.api_version),
                )),
                Vec::new(),
            );
            return;
        }
        publish_api_events(app);
        let snapshot = api_snapshot(app);
        let overviews = crate::session::overview::infos(app);
        let stream = app.api_subscriptions.subscribe(
            client_id,
            subscription.topics.clone(),
            snapshot.clone(),
            overviews,
        );
        let _ = reply.subscribe(snapshot, stream);
        return;
    }
    let response = match request {
        halley_ipc::Request::Outputs => {
            halley_ipc::Response::Outputs(halley_ipc::OutputsResponse {
                outputs: outputs(app),
            })
        }
        halley_ipc::Request::Version => halley_ipc::Response::Version(version_info()),
        halley_ipc::Request::Screenshot(request) => {
            crate::capture::request_screenshot(app, request, reply);
            return;
        }
        halley_ipc::Request::CancelScreenshot { request_handle } => {
            if crate::capture::cancel_portal(app, &request_handle) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error("screenshot request is not active".to_string())
            }
        }
        halley_ipc::Request::ChooseSource(request) => {
            crate::capture::request_source(app, request, reply);
            return;
        }
        halley_ipc::Request::CancelSourceChooser { request_handle } => {
            if crate::capture::cancel_portal(app, &request_handle) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error("source chooser is not active".to_string())
            }
        }
        halley_ipc::Request::BeginWindowCast { window_id } => {
            match crate::capture::resolve_source_window(&app.wayland.space, &app.windows, window_id)
            {
                Ok(window) => {
                    if let Some(surface) = window.wl_surface().map(|surface| surface.into_owned()) {
                        if app.window_rules.applied(&surface).block_screencast {
                            halley_ipc::Response::Error(
                                "window is protected from screencasting".to_string(),
                            )
                        } else {
                            app.capture.screencast.begin_window_cast(client_id, surface);
                            app.refresh_window_cast_rules();
                            app.request_redraw();
                            halley_ipc::Response::Ack
                        }
                    } else {
                        halley_ipc::Response::Error("window is no longer available".to_string())
                    }
                }
                Err(err) => halley_ipc::Response::Error(err.to_string()),
            }
        }
        halley_ipc::Request::RegisterDmabuf(request) => {
            match app.capture.screencast.register(client_id, request, fds) {
                Ok(()) => halley_ipc::Response::Ack,
                Err(message) => halley_ipc::Response::Error(message),
            }
        }
        halley_ipc::Request::RemoveDmabuf {
            stream_handle,
            buffer_id,
        } => {
            app.capture
                .screencast
                .remove(client_id, &stream_handle, buffer_id);
            halley_ipc::Response::Ack
        }
        halley_ipc::Request::CaptureFrame(request) => {
            match crate::capture::screencast::capture_frame(app, client_id, request, fds) {
                Ok(crate::capture::screencast::CaptureFrameResult::Immediate(response)) => {
                    halley_ipc::Response::Frame(response)
                }
                Ok(crate::capture::screencast::CaptureFrameResult::Submitted {
                    response,
                    sync,
                }) => {
                    let pending_reply = Rc::new(RefCell::new(Some(reply)));
                    let completion_reply = pending_reply.clone();
                    let completion = Box::new(move || {
                        if let Some(reply) = completion_reply.borrow_mut().take() {
                            let _ = reply.send(halley_ipc::Response::Frame(response), Vec::new());
                        }
                    });
                    if let Err(message) = app.driver.schedule_render_completion(sync, completion)
                        && let Some(reply) = pending_reply.borrow_mut().take()
                    {
                        let _ = reply.send(halley_ipc::Response::Error(message), Vec::new());
                    }
                    return;
                }
                Err(message) => halley_ipc::Response::Error(message),
            }
        }
        halley_ipc::Request::Window(request) => {
            typed_api_response(crate::session::windows_ipc::handle_request(app, request))
        }
        halley_ipc::Request::Quit => {
            app.show_exit_confirmation();
            halley_ipc::Response::Ack
        }
        halley_ipc::Request::ConfigPath => halley_ipc::Response::ConfigPath(
            app.config_source
                .path()
                .map(|path| path.to_string_lossy().into_owned()),
        ),
        halley_ipc::Request::Dpms { command, output } => {
            app.request_dpms(command, output, move |app, result| {
                let response = match result {
                    Ok(()) => {
                        crate::wayland::session_lock::confirm_unlit_outputs(app);
                        halley_ipc::Response::Ack
                    }
                    Err(message) => typed_api_response(halley_ipc::Response::Error(message)),
                };
                let _ = reply.send(response, Vec::new());
            });
            return;
        }
        halley_ipc::Request::CaptureCapabilities => {
            let capabilities = app.driver.dmabuf_capabilities();
            halley_ipc::Response::CaptureCapabilities(halley_ipc::CaptureCapabilities {
                main_device: capabilities.main_device(),
                dmabuf_formats: capabilities
                    .formats()
                    .iter()
                    .map(|format| halley_ipc::DmabufFormat {
                        fourcc: format.code as u32,
                        modifier: format.modifier.into(),
                    })
                    .collect(),
            })
        }
        halley_ipc::Request::Hello(hello) => {
            if hello.api_version != halley_ipc::HALLEY_API_VERSION {
                halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                    halley_ipc::ServerErrorKind::VersionMismatch,
                    format!("unsupported API version {}", hello.api_version),
                ))
            } else {
                halley_ipc::Response::Hello(halley_ipc::ServerInfo {
                    compositor_version: env!("CARGO_PKG_VERSION").to_string(),
                    api_version: halley_ipc::HALLEY_API_VERSION,
                    ipc_protocol: halley_ipc::HALLEY_IPC_VERSION,
                    capabilities: vec![
                        "commands-v1".into(),
                        "subscriptions-v1".into(),
                        "control-v1".into(),
                        "local-capture-v1".into(),
                        "direct-capture-v1".into(),
                        "silent-capture-v1".into(),
                        "window-move-distance-v1".into(),
                        "window-move-to-v1".into(),
                        "window-state-v1".into(),
                        "zoom-v1".into(),
                        "pins-v1".into(),
                        "window-focus-v1".into(),
                        "tiling-v1".into(),
                        "browse-v1".into(),
                        "carry-v1".into(),
                        "screen-v1".into(),
                        "overview-v1".into(),
                    ],
                })
            }
        }
        halley_ipc::Request::Subscribe(_) => unreachable!(),
        halley_ipc::Request::ConfigReload => match app.config_source.request_reload() {
            true => halley_ipc::Response::Ack,
            false => halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                halley_ipc::ServerErrorKind::NotFound,
                "no configuration file is being watched",
            )),
        },
        halley_ipc::Request::Unused => {
            halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                halley_ipc::ServerErrorKind::Unsupported,
                "this request is no longer supported",
            ))
        }
        halley_ipc::Request::LocalCapture(request) => {
            crate::capture::request_local_capture(app, request, reply);
            return;
        }
        halley_ipc::Request::Capture(request) => {
            crate::capture::request_capture(app, request, false, reply);
            return;
        }
        halley_ipc::Request::CaptureWithOptions { target, silent } => {
            crate::capture::request_capture(app, target, silent, reply);
            return;
        }
        halley_ipc::Request::Control(request) => handle_control_request(app, request),
        halley_ipc::Request::Workspace(request) => {
            crate::session::workspaces_ipc::handle_request(app, request)
        }
        halley_ipc::Request::Tiling(request) => crate::session::commands::tiling(app, request),
        halley_ipc::Request::Browse(request) => crate::session::commands::browse(app, request),
        halley_ipc::Request::Carry(request) => crate::session::commands::carry(app, request),
        halley_ipc::Request::Overview(halley_ipc::OverviewRequest::Set { open }) => {
            crate::session::commands::overview(app, open)
        }
        halley_ipc::Request::Overview(halley_ipc::OverviewRequest::Frame(room)) => {
            let (hold, stream) = mpsc::sync_channel(1);
            crate::session::overview::ask(app, client_id, room, hold);
            reply.hold(stream);
            return;
        }
    };
    let _ = reply.send(response, Vec::new());
}

fn handle_control_request<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    request: halley_ipc::ControlRequest,
) -> halley_ipc::Response {
    use crate::session::commands::direction;
    let action = match request {
        halley_ipc::ControlRequest::WindowTransfer(value) => {
            return match crate::session::placement::transfer_window(session, direction(value)) {
                Ok(()) => halley_ipc::Response::Ack,
                Err(message) => api_error(halley_ipc::ServerErrorKind::InvalidRequest, message),
            };
        }
        halley_ipc::ControlRequest::PanField(value) => {
            return match crate::session::reveal::pan_field(session, direction(value)) {
                Ok(()) => halley_ipc::Response::Ack,
                Err(message) => api_error(halley_ipc::ServerErrorKind::InvalidRequest, message),
            };
        }
        halley_ipc::ControlRequest::MonitorFocus(target) => {
            let target = match target {
                halley_ipc::MonitorFocusTarget::Direction(value) => {
                    halley_config::MonitorTarget::Direction(direction(value))
                }
                halley_ipc::MonitorFocusTarget::Output(name) => {
                    if !session
                        .wayland
                        .space
                        .outputs()
                        .any(|output| output.name() == name)
                    {
                        return api_error(
                            halley_ipc::ServerErrorKind::NotFound,
                            format!("unknown output {name:?}"),
                        );
                    }
                    halley_config::MonitorTarget::Output(name)
                }
            };
            halley_config::Action::MonitorFocus(target)
        }
        halley_ipc::ControlRequest::WindowFocus(value) => {
            return crate::session::commands::focus(session, direction(value));
        }
        halley_ipc::ControlRequest::Pins { shown, output } => {
            return crate::session::commands::pins(session, shown, output);
        }
        halley_ipc::ControlRequest::Zoom { change, output } => {
            return crate::session::commands::zoom(session, change, output);
        }
        halley_ipc::ControlRequest::ShowBasics => {
            // Manual reopening is deliberate: it neither depends on nor changes
            // the one-time first-run state.
            session.show_basics_card();
            return halley_ipc::Response::Ack;
        }
    };
    let Some(socket_name) = session.wayland_display.clone() else {
        return api_error(
            halley_ipc::ServerErrorKind::Internal,
            "Wayland display is not ready",
        );
    };
    crate::session::input::actions::dispatch(
        session,
        action,
        &socket_name,
        None,
        crate::session::input::actions::DispatchOrigin::Other,
    );
    halley_ipc::Response::Ack
}

fn api_error(
    kind: halley_ipc::ServerErrorKind,
    message: impl Into<String>,
) -> halley_ipc::Response {
    halley_ipc::Response::ApiError(halley_ipc::ServerError::new(kind, message))
}

/// Older internal handlers still produce their human-readable diagnostics as
/// `Response::Error`. Normalize those at the public API boundary so clients
/// receive a stable category and never need to inspect message text.
fn typed_api_response(response: halley_ipc::Response) -> halley_ipc::Response {
    let halley_ipc::Response::Error(message) = response else {
        return response;
    };
    halley_ipc::Response::ApiError(categorize(message))
}

pub(crate) fn categorize(message: String) -> halley_ipc::ServerError {
    let normalized = message.to_ascii_lowercase();
    let kind = if normalized.contains("matched multiple") || normalized.contains("ambiguous") {
        halley_ipc::ServerErrorKind::Ambiguous
    } else if normalized.contains("must be")
        || normalized.contains("between 1 and 10")
        || normalized.contains("belongs to output")
    {
        halley_ipc::ServerErrorKind::InvalidRequest
    } else if normalized.contains("not found")
        || normalized.contains("no window")
        || normalized.contains("unknown output")
        || normalized.contains("disappeared")
    {
        halley_ipc::ServerErrorKind::NotFound
    } else {
        halley_ipc::ServerErrorKind::Internal
    };
    halley_ipc::ServerError::new(kind, message)
}

fn outputs<D: crate::session::SessionDriver>(
    app: &crate::session::Session<D>,
) -> Vec<halley_ipc::OutputInfo> {
    let mut outputs = app.driver.output_info();
    let in_use = crate::wayland::focus::selected_output(&app.wayland).map(|output| output.name());
    for output in &mut outputs {
        output.focused = in_use.as_ref() == Some(&output.name);
    }
    outputs
}

fn api_snapshot<D: crate::session::SessionDriver>(
    app: &mut crate::session::Session<D>,
) -> halley_ipc::StateSnapshot {
    let windows = match crate::session::windows_ipc::handle_request(
        app,
        halley_ipc::WindowRequest::List { output: None },
    ) {
        halley_ipc::Response::WindowList(list) => list
            .outputs
            .into_iter()
            .flat_map(|group| group.windows)
            .collect(),
        _ => Vec::new(),
    };
    halley_ipc::StateSnapshot {
        sequence: 0,
        screens: crate::session::windows_ipc::screens(app, &windows),
        outputs: outputs(app),
        windows,
        workspaces: crate::session::workspaces_ipc::list(app, None),
        config_path: app
            .config_source
            .path()
            .map(|path| path.to_string_lossy().into_owned()),
    }
}

pub fn publish_api_events<D: crate::session::SessionDriver>(app: &mut crate::session::Session<D>) {
    if app.api_subscriptions.subscribers.is_empty() {
        return;
    }
    let snapshot = api_snapshot(app);
    let overviews = crate::session::overview::infos(app);
    app.api_subscriptions.publish(snapshot, overviews);
}

pub fn publish_config_reload<D: crate::session::SessionDriver>(
    app: &mut crate::session::Session<D>,
    accepted: bool,
) {
    app.api_subscriptions.publish_event(
        halley_ipc::EventTopic::Config,
        halley_ipc::ApiEvent::ConfigReloaded {
            sequence: 0,
            accepted,
        },
    );
}

#[cfg(test)]
mod typed_error_tests {
    use super::*;

    fn kind(message: &str) -> halley_ipc::ServerErrorKind {
        match typed_api_response(halley_ipc::Response::Error(message.into())) {
            halley_ipc::Response::ApiError(error) => error.kind,
            response => panic!("expected typed API error, got {response:?}"),
        }
    }

    #[test]
    fn classifies_public_control_errors() {
        assert_eq!(
            kind("selector app:term matched multiple windows"),
            halley_ipc::ServerErrorKind::Ambiguous
        );
        assert_eq!(
            kind("window 7 was not found"),
            halley_ipc::ServerErrorKind::NotFound
        );
        assert_eq!(
            kind("distance must be between 1 and 10, got 0"),
            halley_ipc::ServerErrorKind::InvalidRequest
        );
    }
}

#[cfg(test)]
mod resource_limit_tests {
    use super::*;

    #[test]
    fn connection_slots_are_bounded_and_reclaimed() {
        let limit = ConnectionLimit::default();
        let mut slots: Vec<_> = (0..MAX_CLIENTS).map(|_| limit.acquire().unwrap()).collect();
        assert!(limit.acquire().is_none());
        slots.pop();
        assert!(limit.acquire().is_some());
        drop(slots);
        assert_eq!(limit.0.load(Ordering::Acquire), 0);
    }

    #[test]
    fn disconnect_ends_a_deferred_reply_without_waiting_for_its_producer() {
        let (server, client) = UnixStream::pair().unwrap();
        let (_sender, receiver) = mpsc::channel::<()>();
        drop(client);
        assert!(wait_reply(&receiver, &server, None).is_none());
    }

    #[test]
    fn worker_disconnect_emits_cleanup_and_releases_its_slot() {
        let limit = ConnectionLimit::default();
        let (events, receiver) = channel();
        let mut event_loop = calloop::EventLoop::<Vec<u64>>::try_new().unwrap();
        event_loop
            .handle()
            .insert_source(receiver, |event, _, closed| {
                if let Event::Msg(ClientEvent::Closed(id)) = event {
                    closed.push(id);
                }
            })
            .unwrap();
        let (server, client) = UnixStream::pair().unwrap();
        drop(client);
        client_worker(
            server,
            ClientLifetime {
                id: 7,
                events,
                _slot: limit.acquire().unwrap(),
            },
        );
        let mut closed = Vec::new();
        event_loop.dispatch(Duration::ZERO, &mut closed).unwrap();
        assert_eq!(closed, [7]);
        assert_eq!(limit.0.load(Ordering::Acquire), 0);
    }
}
