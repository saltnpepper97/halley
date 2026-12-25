//! Keeps what a test binary logs, so that tests can look for their own lines.
use std::fmt::Debug;
use std::sync::{Mutex, Once};

use tracing::{Event, Level, Subscriber, field::Field};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};
use tracing_subscriber::util::SubscriberInitExt as _;

static RECORDS: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());

struct Records;

impl<S: Subscriber> Layer<S> for Records {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        event.record(&mut |field: &Field, value: &dyn Debug| {
            if field.name() == "message" {
                let record = (*event.metadata().level(), format!("{value:?}"));
                RECORDS.lock().unwrap().push(record);
            }
        });
    }
}

/// Call before what is to be recorded.
pub fn start() {
    static START: Once = Once::new();
    START.call_once(|| tracing_subscriber::registry().with(Records).init());
}

pub fn containing(label: &str) -> Vec<(Level, String)> {
    let records = RECORDS.lock().unwrap();
    records
        .iter()
        .filter(|(_, message)| message.contains(label))
        .cloned()
        .collect()
}
