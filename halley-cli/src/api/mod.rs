//! Talking to the compositor, and the public shape of what it answers.
//!
//! `--json` prints these types, so their names are what scripts and bars rely
//! on. The types of `halley-ipc` are private to Halley and may change.

mod client;
mod error;
mod events;
mod types;

pub use client::{Client, selector_wire};
pub use error::{Error, ErrorKind, Result};
pub use events::{EventStream, EventTopic, Subscription};
pub use types::*;
