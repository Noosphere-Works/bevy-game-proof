//! Observability — logging and tracing infrastructure.
//!
//! Wires `pure::observability`'s decisions (the line, its colours, the
//! level, the file each line goes to) into a tracing subscriber with
//! terminal-level filtering and trace-complete file persistence.

pub mod level;
pub mod theme;

mod field;
mod format;
mod identity;
mod source;
mod writer;

use {
    crate::observability::{
        format::SourceEventFormat,
        theme::{Stream, for_stream},
        writer::{CombinedLogWriter, LevelLogWriter},
    },
    anyhow::Result,
    pure::{
        fault::{Quiet, quiet},
        observability::{filter_directives, level::LogLevel, log_directory},
    },
    std::{collections::HashMap, path::Path, sync::Mutex},
    strum::VariantArray,
    time::OffsetDateTime,
    tracing_appender::non_blocking::{NonBlocking, WorkerGuard},
    tracing_subscriber::{
        EnvFilter, Layer,
        fmt::{format::FmtSpan, layer},
        layer::SubscriberExt,
        registry::Registry,
        util::SubscriberInitExt,
    },
};

/// Per-level non-blocking writers keyed by log level.
pub(crate) type LevelWriters = HashMap<LogLevel, Mutex<NonBlocking>>;

// ---------------------------------------------------------------------------
// LogGuard
// ---------------------------------------------------------------------------

/// Holds non-blocking writer worker guards for the process lifetime.
///
/// Must be held by `main()` — dropping it shuts down the file writer threads.
#[derive(Default)]
pub struct LogGuard {
    #[allow(
        dead_code,
        reason = "retained so WorkerGuard's Drop keeps the file writers alive"
    )]
    guards: Vec<WorkerGuard>,
}

impl LogGuard {
    /// Retain worker guards for the process lifetime.
    #[must_use]
    pub const fn new(guards: Vec<WorkerGuard>) -> Self {
        Self { guards }
    }
}

/// Initialise tracing with filtered console output and trace-complete file logging.
///
/// `crate_target`, when set, includes the crate's complete event stream.
///
/// # Errors
///
/// Returns an error if the configured logging pipeline cannot be initialised.
pub fn init(log_root: Option<&Path>, crate_target: Option<&str>) -> Result<LogGuard> {
    let log_dir = log_root.map(log_directory);
    let local_offset = log_root.map(|_| OffsetDateTime::now_local());
    let console_level = LogLevel::default();
    let filter = EnvFilter::new(filter_directives(crate_target));

    let (non_blocking, guards) = log_dir.map_or_else(
        || (None, Vec::new()),
        |log_dir| {
            let (writers, guards) = per_level_writers(&log_dir);

            (Some(writers), guards)
        },
    );

    Registry::default()
        .with(
            layer()
                .with_ansi(for_stream(Stream::Stderr).colours())
                // np:mutant replace | with ^ in init // ENTER and CLOSE are separate bits, so ^ makes the same set as |
                .with_span_events(FmtSpan::ENTER | FmtSpan::CLOSE)
                .event_format(SourceEventFormat)
                .with_writer(CombinedLogWriter {
                    non_blocking,
                    console_level,
                })
                .with_filter(filter),
        )
        .init();

    if let Some(offset) = local_offset {
        quiet(
            Quiet::Cosmetic,
            "read the time zone for the log's days, which turn at midnight UTC",
            offset,
        );
    }

    Ok(LogGuard::new(guards))
}

// ---------------------------------------------------------------------------
// Per-level file writers
// ---------------------------------------------------------------------------

/// Create one non-blocking file writer per log level under `log_dir`.
///
/// Returns the writers (keyed by level) and their worker guards.
fn per_level_writers(log_dir: &Path) -> (LevelWriters, Vec<WorkerGuard>) {
    let mut map = HashMap::new();
    let mut guards = Vec::with_capacity(LogLevel::VARIANTS.len());

    for level in LogLevel::VARIANTS {
        let (non_blocking, guard) =
            NonBlocking::new(LevelLogWriter::new(log_dir.to_path_buf(), *level));

        map.insert(*level, Mutex::new(non_blocking));
        guards.push(guard);
    }

    (map, guards)
}

#[cfg(test)]
mod tests {
    use {
        crate::observability::{format::SourceEventFormat, init},
        pure::fault::{Note, note},
        std::{
            fs::{read_dir, read_to_string},
            io::{Read, pipe},
            sync::Arc,
        },
        tempfile::tempdir,
        tracing::{debug_span, info_span, subscriber::with_default},
        tracing_subscriber::{
            fmt::{format::FmtSpan, layer},
            layer::SubscriberExt,
            registry::Registry,
        },
    };

    /// The lines `emit` writes through the line format `init` installs:
    /// they go into a pipe the test reads once the subscriber is gone.
    fn logged(emit: impl FnOnce()) -> Vec<String> {
        let (mut reader, writer) = pipe().unwrap();
        let subscriber = Registry::default().with(
            layer()
                .with_ansi(false)
                .with_span_events(FmtSpan::ENTER | FmtSpan::CLOSE)
                .event_format(SourceEventFormat)
                .with_writer(Arc::new(writer)),
        );

        with_default(subscriber, emit);

        let mut text = String::new();

        reader.read_to_string(&mut text).unwrap();

        text.lines()
            .map(|line| line.split_once(' ').unwrap().1.to_owned())
            .collect()
    }

    #[test]
    fn a_line_names_its_span_or_writer_and_an_event_its_spans_id() {
        let lines = logged(|| {
            let span = info_span!("serve", port = 8080);
            let entered = span.enter();

            note(Note::State, "listening", "ready", &[("peer", &"client")]);
            drop(entered);
        });
        let span = lines[0].split_whitespace().nth(1).unwrap();
        let event = lines[1].split_whitespace().nth(1).unwrap();
        let (at, said) = lines[1].split_once("] ").unwrap();

        assert_eq!(lines.len(), 3, "{lines:#?}");
        assert_eq!(
            lines[0],
            format!("INFO  {span} •     [observability::tests::serve] ▶ port=8080")
        );
        assert!(
            at.starts_with(&format!("INFO  {event} ↳ {span} [{}:", file!())),
            "{at}"
        );
        assert_eq!(said, "• listening | detail=ready peer=client");
        assert!(
            lines[2].starts_with(&format!(
                "INFO  {span} •     [observability::tests::serve] ◀ | time.busy="
            )),
            "{}",
            lines[2]
        );
        assert_ne!(span, event);
    }

    #[test]
    fn init_files_each_line_under_its_day_in_every_level_that_includes_it() {
        let root = tempdir().unwrap();
        let guard = init(Some(root.path()), None).unwrap();

        // At debug, under the console's level: the lines go to the files only.
        debug_span!("save").in_scope(|| note(Note::Timing, "saved", "took 3ms", &[]));
        drop(guard);

        let days = read_dir(root.path().join(".noosphere/log"))
            .unwrap()
            .map(|day| day.unwrap().path())
            .collect::<Vec<_>>();
        let [day] = days.as_slice()
        else {
            panic!("{days:?}");
        };
        let debug = read_to_string(day.join("debug.log")).unwrap();
        let shown = debug
            .lines()
            .filter_map(|line| line.split_once(" [").map(|(_, shown)| shown))
            .filter(|shown| !shown.contains("a failure kept quiet"))
            .map(|shown| {
                shown
                    .split_once(" | time.")
                    .map_or(shown, |(before, _)| before)
            })
            .collect::<Vec<_>>();

        assert_eq!(read_to_string(day.join("trace.log")).unwrap(), debug);
        assert!(read_dir(day).unwrap().all(|file| {
            let name = file.unwrap().file_name();

            name == "debug.log" || name == "trace.log"
        }));
        assert_eq!(shown[0], "observability::tests::save] ▶", "{debug}");
        assert!(shown[1].ends_with("] • saved | detail=took 3ms"), "{debug}");
        assert_eq!(shown[2], "observability::tests::save] ◀", "{debug}");
    }
}
