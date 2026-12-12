//! Observability decisions over plain values.
//!
//! What a log line says and how it is painted, which level a name means,
//! which file a line goes to. `agnostic` reads the clock, the environment
//! and tracing's events, and carries them out.

pub mod format;
pub mod identity;
pub mod level;
pub mod source;
pub mod theme;
pub mod writer;

use {
    logbook::TARGET,
    std::path::{Path, PathBuf},
};

/// The subscriber's filter: warnings from every crate, and every event from
/// `agnostic`, from the log's writer, under [`logbook::TARGET`], and from
/// `crate_target` when one is given.
#[must_use]
pub fn filter_directives(crate_target: Option<&str>) -> String {
    let own = crate_target.map_or_else(String::new, |target| format!(",{target}=trace"));

    format!("warn,agnostic=trace,{TARGET}=trace{own}")
}

/// Where the project at `root` keeps its log files.
#[must_use]
pub fn log_directory(root: &Path) -> PathBuf {
    root.join(".noosphere").join("log")
}

#[cfg(test)]
mod tests {
    use {
        crate::observability::{filter_directives, log_directory},
        std::path::Path,
    };

    #[test]
    fn the_filter_lets_every_event_of_agnostic_the_log_and_the_crate_through() {
        let cases = [
            (None, "warn,agnostic=trace,logbook=trace"),
            (Some("ctl"), "warn,agnostic=trace,logbook=trace,ctl=trace"),
        ];

        for (crate_target, directives) in cases {
            assert_eq!(
                filter_directives(crate_target),
                directives,
                "{crate_target:?}"
            );
        }
    }

    #[test]
    fn the_log_lives_under_the_projects_noosphere_folder() {
        assert_eq!(
            log_directory(Path::new("/work/shop")),
            Path::new("/work/shop/.noosphere/log")
        );
    }
}
