//! What the log files hold and where: one file per level and day, without
//! the console's colour escapes.

use {
    crate::observability::level::LogLevel,
    std::path::{Path, PathBuf},
    time::Date,
};

#[derive(Clone, Copy, Debug, Default)]
enum AnsiStripState {
    #[default]
    Ground,
    Escape,
    ControlSequence,
}

/// Strips ANSI escape sequences from bytes written in pieces, so a sequence
/// split across two writes is still stripped.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnsiStripper {
    state: AnsiStripState,
}

impl AnsiStripper {
    /// `buffer` without the escape sequences in it, carrying a sequence
    /// left open over to the next call.
    pub fn strip(&mut self, buffer: &[u8]) -> Vec<u8> {
        let mut output = Vec::with_capacity(buffer.len());

        for byte in buffer {
            match (self.state, *byte) {
                (AnsiStripState::Ground, 0x1b) => self.state = AnsiStripState::Escape,
                (AnsiStripState::Ground, byte) => output.push(byte),
                (AnsiStripState::Escape, b'[') => self.state = AnsiStripState::ControlSequence,
                (AnsiStripState::Escape, _) => self.state = AnsiStripState::Ground,
                (AnsiStripState::ControlSequence, byte) if (0x40..=0x7e).contains(&byte) => {
                    self.state = AnsiStripState::Ground;
                }
                (AnsiStripState::ControlSequence, _) => {}
            }
        }

        output
    }
}

/// The file under `log_root` that holds `level`'s lines for `date`.
#[must_use]
pub fn daily_log_path(log_root: &Path, date: Date, level: LogLevel) -> PathBuf {
    log_root.join(date.to_string()).join(format!("{level}.log"))
}

#[cfg(test)]
mod tests {
    use {
        crate::observability::{
            level::LogLevel,
            writer::{AnsiStripper, daily_log_path},
        },
        std::path::Path,
        time::{Date, Month},
    };

    #[test]
    fn colour_escapes_go_even_when_a_write_splits_one() {
        let cases: [(&[&str], &str); 3] = [
            (&["plain text"], "plain text"),
            (
                &["\x1b[1m\x1b[36mbold cyan\x1b[0m, then plain"],
                "bold cyan, then plain",
            ),
            (
                &["half \x1b[3", "1mred\x1b", "[0m and \x1bXplain"],
                "half red and plain",
            ),
        ];

        for (writes, expected) in cases {
            let mut stripper = AnsiStripper::default();
            let kept = writes
                .iter()
                .flat_map(|write| stripper.strip(write.as_bytes()))
                .collect::<Vec<_>>();

            assert_eq!(String::from_utf8(kept).unwrap(), expected, "{writes:?}");
        }
    }

    #[test]
    fn a_line_lands_in_its_days_folder_under_its_levels_name() {
        let date = Date::from_calendar_date(2026, Month::December, 9).unwrap();

        assert_eq!(
            daily_log_path(Path::new("/work/shop/.noosphere/log"), date, LogLevel::Warn),
            Path::new("/work/shop/.noosphere/log/2026-12-09/warn.log")
        );
    }
}
