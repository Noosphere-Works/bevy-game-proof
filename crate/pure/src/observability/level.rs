//! Log level: the severity threshold for terminal output.

use {
    std::{
        error::Error,
        fmt::{Display, Formatter, Result as FormatResult},
        str::FromStr,
    },
    strum::VariantArray,
};

/// Severity level for terminal emission; persisted logs retain every level.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, VariantArray)]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

/// A level name no [`LogLevel`] answers to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownLevel(pub String);

impl LogLevel {
    /// String representation used in filenames and display.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    /// Whether this threshold allows events of the given `event_level`.
    #[must_use]
    pub const fn includes(self, event_level: Self) -> bool {
        self.severity() >= event_level.severity()
    }

    /// Numeric severity — higher is more verbose.
    const fn severity(self) -> u8 {
        match self {
            Self::Error => 1,
            Self::Warn => 2,
            Self::Info => 3,
            Self::Debug => 4,
            Self::Trace => 5,
        }
    }
}

impl Display for LogLevel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for LogLevel {
    type Err = UnknownLevel;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "error" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            other => Err(UnknownLevel(other.to_owned())),
        }
    }
}

impl Display for UnknownLevel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        write!(formatter, "unknown log level: {}", self.0)
    }
}

impl Error for UnknownLevel {}

#[cfg(test)]
mod tests {
    use {
        crate::observability::level::{LogLevel, UnknownLevel},
        strum::VariantArray,
    };

    #[test]
    fn a_threshold_includes_its_own_level_and_every_quieter_one() {
        let order = LogLevel::VARIANTS;

        for (threshold_rank, threshold) in order.iter().enumerate() {
            for (event_rank, event) in order.iter().enumerate() {
                assert_eq!(
                    threshold.includes(*event),
                    event_rank <= threshold_rank,
                    "{threshold} includes {event}"
                );
            }
        }
    }

    #[test]
    fn a_level_reads_back_from_its_name_in_any_case() {
        let cases = [
            ("error", Ok(LogLevel::Error)),
            ("WARN", Ok(LogLevel::Warn)),
            ("Warning", Ok(LogLevel::Warn)),
            ("info", Ok(LogLevel::Info)),
            ("debug", Ok(LogLevel::Debug)),
            ("TRACE", Ok(LogLevel::Trace)),
            ("Loud", Err(UnknownLevel("loud".to_owned()))),
        ];

        for (name, level) in cases {
            assert_eq!(name.parse::<LogLevel>(), level, "{name}");
        }

        for level in LogLevel::VARIANTS {
            assert_eq!(level.to_string().parse(), Ok(*level), "{level:?}");
        }
    }
}
