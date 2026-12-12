//! The tracing side of the log level: which [`LogLevel`] a tracing event has.

use {pure::observability::level::LogLevel, tracing::Level};

/// Map a tracing metadata level onto the local [`LogLevel`] threshold.
#[must_use]
pub const fn level_from_tracing(level: &Level) -> LogLevel {
    match *level {
        Level::ERROR => LogLevel::Error,
        Level::WARN => LogLevel::Warn,
        Level::INFO => LogLevel::Info,
        Level::DEBUG => LogLevel::Debug,
        Level::TRACE => LogLevel::Trace,
    }
}
