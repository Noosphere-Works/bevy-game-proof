//! Per-level file writers and combined console/file sinks.

use {
    crate::observability::{LevelWriters, level::level_from_tracing},
    pure::observability::{
        level::LogLevel,
        writer::{AnsiStripper, daily_log_path},
    },
    std::{
        fs::{OpenOptions, create_dir_all},
        io::{Result as IoResult, Write, stderr},
        path::PathBuf,
        sync::{Mutex, PoisonError},
    },
    strum::VariantArray,
    time::{Date, OffsetDateTime},
    tracing::Metadata,
    tracing_appender::non_blocking::NonBlocking,
    tracing_subscriber::fmt::MakeWriter,
};

/// Blocking writer that appends one log level into the daily rotation tree.
pub(super) struct LevelLogWriter {
    log_root: PathBuf,
    level: LogLevel,
}

/// Fan-out writer that mirrors events to stderr and matching level files.
pub(super) struct CombinedLogWriter {
    pub(super) non_blocking: Option<LevelWriters>,
    pub(super) console_level: LogLevel,
}

pub(super) struct CombinedLogSink<'writer> {
    console: Option<Box<dyn Write + Send + 'writer>>,
    files: Vec<&'writer Mutex<NonBlocking>>,
    stripper: AnsiStripper,
}

impl LevelLogWriter {
    pub(super) const fn new(log_root: PathBuf, level: LogLevel) -> Self {
        Self { log_root, level }
    }
}

impl Write for LevelLogWriter {
    fn write(&mut self, buf: &[u8]) -> IoResult<usize> {
        let path = daily_log_path(&self.log_root, current_rotation_date(), self.level);

        if let Some(parent) = path.parent() {
            create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new().create(true).append(true).open(path)?;

        file.write_all(buf)?;

        Ok(buf.len())
    }

    fn flush(&mut self) -> IoResult<()> {
        Ok(())
    }
}

impl<'writer> MakeWriter<'writer> for CombinedLogWriter {
    type Writer = CombinedLogSink<'writer>;

    fn make_writer(&'writer self) -> Self::Writer {
        self.writer_for(LogLevel::Info)
    }

    fn make_writer_for(&'writer self, metadata: &Metadata<'_>) -> Self::Writer {
        self.writer_for(level_from_tracing(metadata.level()))
    }
}

impl CombinedLogWriter {
    fn writer_for(&self, level: LogLevel) -> CombinedLogSink<'_> {
        CombinedLogSink {
            console: self
                .console_level
                .includes(level)
                .then(|| -> Box<dyn Write + Send> { Box::new(stderr()) }),
            files: self.non_blocking.as_ref().map_or_default(|writers| {
                LogLevel::VARIANTS
                    .iter()
                    .filter(|resolution| resolution.includes(level))
                    .filter_map(|resolution| writers.get(resolution))
                    .collect()
            }),
            stripper: AnsiStripper::default(),
        }
    }
}

impl Write for CombinedLogSink<'_> {
    fn write(&mut self, buffer: &[u8]) -> IoResult<usize> {
        if let Some(console) = &mut self.console {
            console.write_all(buffer)?;
        }

        let stripped = self.stripper.strip(buffer);

        for file in &self.files {
            file.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .write_all(&stripped)?;
        }

        Ok(buffer.len())
    }

    fn flush(&mut self) -> IoResult<()> {
        if let Some(console) = &mut self.console {
            console.flush()?;
        }

        for file in &self.files {
            file.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .flush()?;
        }

        Ok(())
    }
}

fn current_rotation_date() -> Date {
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .date()
}
