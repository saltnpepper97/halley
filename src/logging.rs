//! Halley's log: what matters on the console, everything in a file.

use std::fmt::Write as _;
use std::io::{IsTerminal as _, Write as _};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tracing::Level;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer, filter::Targets};

use crate::rotating_log::RotatingLog;

const LOG_FILE_NAME: &str = "halley.log";
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// Starts logging. A log file that cannot be written is reported on the console
/// and does not prevent the compositor from starting.
pub fn init() {
    let file = halley_ipc::ensure_runtime_dir().and_then(|directory| {
        let path = directory.join(LOG_FILE_NAME);
        let mut file = RotatingLog::new(&path, MAX_LOG_BYTES)?;
        let pid = std::process::id();
        file.append(format!("==== halley (pid={pid}) ====\n").as_bytes())?;
        Ok((file, path))
    });
    let (file, outcome) = match file {
        Ok((file, path)) => (Some(file), Ok(path)),
        Err(err) => (None, Err(err)),
    };
    let log = Log {
        file: file.map(Mutex::new),
        color: std::io::stdout().is_terminal(),
    };
    let _ = tracing_subscriber::registry()
        .with(log.with_filter(wanted()))
        .try_init();
    match outcome {
        Ok(path) => tracing::info!("file logging enabled at {}", path.display()),
        Err(err) => tracing::warn!("file logging unavailable: {err}"),
    }
}

/// Everything Halley says, and a little of Smithay.
///
/// Deliberately narrow, because this is diagnostic weight on a hot path. Only
/// Smithay's DRM backend is opened up to `info`, which is where connector and
/// mode changes are announced. `debug` for that target is *not* wanted: the
/// atomic surface debug-logs the entire commit request, several screenfuls per
/// modeset.
fn wanted() -> Targets {
    Targets::new()
        .with_target(env!("CARGO_CRATE_NAME"), Level::DEBUG)
        .with_target("smithay", Level::WARN)
        .with_target("smithay::backend::drm", Level::INFO)
}

struct Log {
    file: Option<Mutex<RotatingLog>>,
    color: bool,
}

impl Log {
    /// Logging must never stop the compositor, so failed writes are dropped.
    fn write(&self, level: Level, message: &str) {
        let (label, color) = match level {
            Level::ERROR => ("error:", 31),
            Level::WARN => ("warn: ", 33),
            Level::INFO => ("info: ", 32),
            _ => ("debug:", 90),
        };
        if level <= Level::INFO {
            let mut console = std::io::stdout().lock();
            let _ = if self.color {
                writeln!(console, "\x1b[{color}m{label}\x1b[0m {message}")
            } else {
                writeln!(console, "{label} {message}")
            };
        }
        if let Some(file) = &self.file {
            let line = format!("[{}] {label} {message}\n", local_time(SystemTime::now()));
            let mut file = file.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let _ = file.append(line.as_bytes());
        }
    }
}

/// `2026-12-24 02:45:53.585 -0400`
fn local_time(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let seconds = since.as_secs() as libc::time_t;
    let mut buffer = [0_u8; 40];
    let mut part = |format: &std::ffi::CStr| {
        // SAFETY: an all-zero `tm` is valid, `localtime_r` fills it, and
        // `strftime` writes at most the length of the buffer it is given.
        let length = unsafe {
            let mut parts: libc::tm = std::mem::zeroed();
            libc::localtime_r(&seconds, &mut parts);
            libc::strftime(
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                format.as_ptr(),
                &parts,
            )
        };
        String::from_utf8_lossy(&buffer[..length]).into_owned()
    };
    let (day, zone) = (part(c"%Y-%m-%d %H:%M:%S"), part(c"%z"));
    format!("{day}.{:03} {zone}", since.subsec_millis())
}

static UNKNOWN_X11_ASSOCIATIONS: AtomicU64 = AtomicU64::new(0);

impl<S: tracing::Subscriber> Layer<S> for Log {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let mut fields = EventFields::default();
        event.record(&mut fields);
        let message = fields.finish();
        if message.is_empty() {
            return;
        }
        let level = *event.metadata().level();
        let target = event.metadata().target();
        if !target.starts_with("smithay") {
            return self.write(level, &message);
        }
        if destroyed_x11_attribute_race(target, &message) {
            return;
        }
        let level = match level {
            Level::WARN if known_benign_smithay_warning(target, &message) => Level::DEBUG,
            // Smithay's `info` lands in the file only: a per-modeset connector
            // list has no business on the console.
            Level::INFO => Level::DEBUG,
            level => level,
        };
        match unknown_x11_association(target, &message) {
            None | Some(1) => self.write(level, &format!("{target}: {message}")),
            Some(count) if count.is_power_of_two() => self.write(
                Level::WARN,
                &format!(
                    "{target}: suppressed repeated unknown X11 surface associations count={count}"
                ),
            ),
            Some(_) => {}
        }
    }
}

fn known_benign_smithay_warning(target: &str, message: &str) -> bool {
    // Smithay deliberately continues after this legacy drmSetMaster call:
    // current kernels authorize the modesetting fd without it. A genuine
    // permission/output failure still surfaces from DrmDevice/output setup.
    (target == "smithay::backend::drm::device::fd"
        && message == "Unable to become drm master, assuming unprivileged mode")
        // CreateNotify is followed by an asynchronous GetGeometry request in
        // Smithay's XWM. Some toolkit helper windows disappear before the
        // reply arrives, producing BadDrawable even though the compositor has
        // no stale state to recover. Keep every other XWM failure visible.
        || (target == "smithay::xwayland::xwm"
            && message.starts_with("Failed to handle X11 event")
            && message.contains("error_kind: Drawable")
            && message.contains("request_name: Some(\"GetGeometry\")"))
}

/// A helper window can disappear between CreateNotify and Smithay's attribute
/// lookup. It returns before registering the window, leaving no stale state;
/// a native create/destroy fixture confirms this. Drop only this exact race so
/// it cannot flood either log. Other X11 requests and connection errors remain
/// visible, as do device failures.
fn destroyed_x11_attribute_race(target: &str, message: &str) -> bool {
    target == "smithay::xwayland::xwm"
        && message.starts_with("Failed to handle X11 event")
        && message.contains("error_kind: Window, error_code: 3,")
        && message.contains("major_opcode: 3,")
        && message.contains("request_name: Some(\"GetWindowAttributes\")")
}

/// Keep Smithay's structured context. Its XWM failure event puts the useful
/// `id` and `err` values in fields rather than in `message`.
#[derive(Default)]
struct EventFields {
    message: String,
    fields: Vec<(String, String)>,
}

impl EventFields {
    fn finish(self) -> String {
        let mut rendered = self.message;
        for (name, value) in self.fields {
            if !rendered.is_empty() {
                rendered.push(' ');
            }
            let _ = write!(rendered, "{name}={value}");
        }
        rendered
    }

    fn record_value(&mut self, field: &tracing::field::Field, value: String) {
        match field.name() {
            "message" => self.message = value,
            name if name.starts_with("log.") => {}
            name => self.fields.push((name.to_string(), value)),
        }
    }
}

impl tracing::field::Visit for EventFields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.record_value(field, format!("{value:?}"));
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.record_value(field, format!("{value:?}"));
    }

    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        self.record_value(field, value.to_string());
    }

    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        self.record_value(field, value.to_string());
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        self.record_value(field, value.to_string());
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        self.record_value(field, value.to_string());
    }
}

/// How often this warning came, for the one that Smithay repeats without end.
fn unknown_x11_association(target: &str, message: &str) -> Option<u64> {
    (target == "smithay::wayland::xwayland_shell"
        && message.starts_with("Unknown X11 window associated to wl_surface in commit hook"))
    .then(|| UNKNOWN_X11_ASSOCIATIONS.fetch_add(1, Ordering::Relaxed) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_have_milliseconds_and_a_zone() {
        let time = local_time(UNIX_EPOCH + Duration::from_millis(1_700_000_000_007));
        assert_eq!(time.len(), "2026-12-24 02:45:53.585 -0400".len());
        assert!(time.starts_with("2023-11-1"));
        assert_eq!(&time[19..23], ".007");
    }

    #[test]
    fn only_the_known_new_kernel_drm_fallback_is_downgraded() {
        assert!(known_benign_smithay_warning(
            "smithay::backend::drm::device::fd",
            "Unable to become drm master, assuming unprivileged mode"
        ));
        assert!(!known_benign_smithay_warning(
            "smithay::backend::drm::device::fd",
            "Failed to drop drm master state"
        ));
        assert!(!known_benign_smithay_warning(
            "smithay::backend::drm",
            "Unable to become drm master, assuming unprivileged mode"
        ));
    }

    #[test]
    fn only_destroyed_drawable_geometry_races_are_downgraded() {
        let race = concat!(
            "Failed to handle X11 event id=0 err=X11Error(X11Error { ",
            "error_kind: Drawable, error_code: 9, request_name: Some(\"GetGeometry\") })"
        );
        assert!(known_benign_smithay_warning("smithay::xwayland::xwm", race));
        assert!(!known_benign_smithay_warning(
            "smithay::xwayland::xwm",
            "Failed to handle X11 event id=0 err=BadWindow"
        ));
        assert!(!known_benign_smithay_warning("some::other::target", race));
    }

    #[test]
    fn destroyed_window_attribute_race_is_suppressed_but_other_x11_failures_stay_visible() {
        let race = concat!(
            "Failed to handle X11 event id=0 err=X11Error(X11Error { ",
            "error_kind: Window, error_code: 3, sequence: 20, bad_value: 30, ",
            "minor_opcode: 0, major_opcode: 3, extension_name: None, ",
            "request_name: Some(\"GetWindowAttributes\") })"
        );
        assert!(destroyed_x11_attribute_race("smithay::xwayland::xwm", race));
        assert!(!destroyed_x11_attribute_race("some::other::target", race));
        for other in [
            race.replace("GetWindowAttributes", "ConfigureWindow"),
            race.replace("error_code: 3", "error_code: 10"),
            race.replace("major_opcode: 3,", "major_opcode: 12,"),
            "Failed to handle X11 event id=0 err=ConnectionError".into(),
        ] {
            assert!(!destroyed_x11_attribute_race(
                "smithay::xwayland::xwm",
                &other
            ));
        }
    }

    #[test]
    fn structured_fields_are_retained_after_the_message() {
        let fields = EventFields {
            message: "Failed to handle X11 event".to_string(),
            fields: vec![
                ("id".to_string(), "3".to_string()),
                ("err".to_string(), "BadWindow(42)".to_string()),
            ],
        };

        assert_eq!(
            fields.finish(),
            "Failed to handle X11 event id=3 err=BadWindow(42)"
        );
    }
}
