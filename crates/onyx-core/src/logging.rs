//! Minimal structured tracing subscriber. Output goes to stderr so systemd/journald can collect it.
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::field::{Field, Visit};
use tracing::{
    Event, Level, Metadata, Subscriber,
    span::{Attributes, Id, Record},
};

pub struct OnyxSubscriber {
    max_level: Level,
    next_id: AtomicU64,
}
impl OnyxSubscriber {
    pub fn new(max_level: Level) -> Self {
        Self {
            max_level,
            next_id: AtomicU64::new(1),
        }
    }
}
impl Subscriber for OnyxSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        rank(*metadata.level()) <= rank(self.max_level)
    }
    fn new_span(&self, _attrs: &Attributes<'_>) -> Id {
        Id::from_u64(self.next_id.fetch_add(1, Ordering::Relaxed))
    }
    fn record(&self, _span: &Id, _values: &Record<'_>) {}
    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        if !self.enabled(metadata) {
            return;
        }
        let mut visitor = Fields::default();
        event.record(&mut visitor);
        eprintln!(
            "level={} target={} {}",
            metadata.level(),
            metadata.target(),
            visitor.0
        );
    }
    fn enter(&self, _span: &Id) {}
    fn exit(&self, _span: &Id) {}
}
fn rank(level: Level) -> u8 {
    match level {
        Level::ERROR => 0,
        Level::WARN => 1,
        Level::INFO => 2,
        Level::DEBUG => 3,
        Level::TRACE => 4,
    }
}
#[derive(Default)]
struct Fields(String);
impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write;
        let _ = write!(self.0, "{}={value:?} ", field.name());
    }
}
pub fn init_logging(level: &str) -> Result<(), String> {
    let level = match level {
        "trace" => Level::TRACE,
        "debug" => Level::DEBUG,
        "info" => Level::INFO,
        "warn" => Level::WARN,
        "error" => Level::ERROR,
        _ => return Err(format!("unknown log level '{level}'")),
    };
    tracing::subscriber::set_global_default(OnyxSubscriber::new(level)).map_err(|e| e.to_string())
}
