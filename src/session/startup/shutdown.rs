//! Ends the session through the event loop when Halley is asked to terminate,
//! so services stop and the display is handed back, as when quitting.
//!
//! The handlers write to a self-pipe. Blocking the signals and reading a
//! signalfd instead would leave them blocked in every program Halley starts.

use std::io::Read;
use std::os::unix::net::UnixStream;

use calloop::generic::Generic;
use calloop::{Interest, LoopHandle, Mode, PostAction};
use signal_hook::SigId;
use signal_hook::consts::signal::{SIGHUP, SIGINT, SIGTERM};

use super::{Session, SessionDriver};

const SIGNALS: [i32; 3] = [SIGINT, SIGTERM, SIGHUP];

/// Puts the default behaviour of the signals back when dropped.
pub(super) struct TerminationSignals(Vec<SigId>);

impl Drop for TerminationSignals {
    fn drop(&mut self) {
        for id in self.0.drain(..) {
            signal_hook::low_level::unregister(id);
        }
    }
}

pub(super) fn install<D: SessionDriver + 'static>(
    handle: &LoopHandle<'static, Session<D>>,
) -> Result<TerminationSignals, Box<dyn std::error::Error>> {
    listen(handle, &SIGNALS, |session: &mut Session<D>| {
        eventline::info!("session: asked to terminate; shutting down");
        session.driver.stop();
    })
}

fn listen<S: 'static>(
    handle: &LoopHandle<'static, S>,
    signals: &[i32],
    mut stop: impl FnMut(&mut S) + 'static,
) -> Result<TerminationSignals, Box<dyn std::error::Error>> {
    let (reader, writer) = UnixStream::pair()?;
    reader.set_nonblocking(true)?;
    let mut registered = TerminationSignals(Vec::new());
    for signal in signals {
        registered.0.push(signal_hook::low_level::pipe::register(
            *signal,
            writer.try_clone()?,
        )?);
    }
    handle.insert_source(
        Generic::new(reader, Interest::READ, Mode::Level),
        move |_, reader, state| {
            let mut reader = &**reader;
            let mut buffer = [0; 64];
            while reader.read(&mut buffer).is_ok_and(|read| read > 0) {}
            stop(state);
            Ok(PostAction::Continue)
        },
    )?;
    Ok(registered)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    #[test]
    fn a_signal_reaches_the_event_loop_once() {
        // Harmless by default, so a failure cannot end the test process.
        let signal = signal_hook::consts::signal::SIGURG;
        let mut event_loop = calloop::EventLoop::<u32>::try_new().unwrap();
        let _signals = super::listen(&event_loop.handle(), &[signal], |stops: &mut u32| {
            *stops += 1
        })
        .unwrap();
        let mut stops = 0;

        signal_hook::low_level::raise(signal).unwrap();
        for _ in 0..2 {
            event_loop
                .dispatch(Some(Duration::from_millis(20)), &mut stops)
                .unwrap();
        }
        assert_eq!(stops, 1);
    }
}
