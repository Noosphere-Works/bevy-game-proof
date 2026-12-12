//! The one path a failure takes, and the log's lines.
//!
//! A failure is a value, never a log call, and it has four moves:
//!
//! 1. propagate it (`?`) to a caller that makes one of the moves below;
//! 2. carry it in an outcome the caller routes: an HTTP response, an exit
//!    status, a returned error a CLI's `main` prints;
//! 3. report it: show it where it belongs, and hand the [`Fault`] to
//!    [`report`], which writes the log's copy; or, when the run goes on
//!    past it, hand it to [`warn`];
//! 4. keep it quiet on purpose with [`quiet`], naming one of the closed
//!    [`Quiet`] reasons: the log keeps it, the person doesn't see it.
//!
//! Report a failure or return it, never both. [`note`] writes what is not a
//! failure. The level follows the kind; no caller picks it. [`report`],
//! [`warn`] and [`note`] take named fields, `(key, &value)` pairs, which
//! the line shows as `| key=value` after its fixed fields, in order.
//! [`logbook`] is the log's one writer; this module is the only code in
//! `pure` that names it.
//!
//! Writing is a side channel: it changes no value this module returns, and
//! with no subscriber installed it does nothing.

use {
    logbook::{
        Field, Level, fault as log_fault, note as log_note, quiet as log_quiet,
        warning as log_warning,
    },
    std::{fmt::Display, panic::Location},
};

/// Why a failure is kept from the person: the closed list of silences. A
/// new kind of silence is a new variant here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quiet {
    /// Tidying after the outcome is decided: a temporary removed, a socket
    /// already shut.
    Tidy,
    /// The one to tell is gone.
    Gone,
    /// It recovers by itself, and nothing waits on it meanwhile.
    Recovers,
    /// Only a decoration is missing; the thing itself still works.
    Cosmetic,
}

/// What [`note`] writes: never a failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Note {
    /// A change of state: a server listening, a run started.
    State,
    /// What another program said.
    Said,
    /// How long a step took.
    Timing,
}

/// A failure that happened once: what failed, why, and what comes next.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fault {
    /// What failed, as the person reads it.
    pub what: String,
    /// Why, as the system said it.
    pub why: String,
    /// What the person can do, or what happens next, when there is
    /// something to say.
    pub next: Option<String>,
}

impl Quiet {
    /// The reason in a few words, as the log names it.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Tidy => "tidying after the outcome",
            Self::Gone => "no one is left to tell",
            Self::Recovers => "it recovers by itself",
            Self::Cosmetic => "only a decoration is missing",
        }
    }
}

impl Note {
    /// How loud the log writes it: the level follows the kind.
    #[must_use]
    pub const fn level(self) -> Level {
        match self {
            Self::State | Self::Said => Level::Info,
            Self::Timing => Level::Debug,
        }
    }
}

/// Write the log's copy of `fault`, with `fields`, reported by the caller.
#[track_caller]
pub fn report(fault: &Fault, fields: &[Field<'_>]) {
    log_fault(
        &fault.what,
        &fault.why,
        fault.next.as_deref(),
        fields,
        Location::caller(),
    );
}

/// Write `fault`, with `fields`, as a warning: a failure the caller's run
/// goes on past.
#[track_caller]
pub fn warn(fault: &Fault, fields: &[Field<'_>]) {
    log_warning(
        &fault.what,
        &fault.why,
        fault.next.as_deref(),
        fields,
        Location::caller(),
    );
}

/// Keep `result`'s failure from the person for `reason`: it is logged as
/// `step` with the reason, and nothing else. The value when it succeeded.
#[track_caller]
pub fn quiet<T, E: Display>(reason: Quiet, step: &'static str, result: Result<T, E>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            log_quiet(reason.reason(), step, &error, Location::caller());

            None
        }
    }
}

/// Write `what`, with `detail` and `fields`, to the log as a note of
/// `kind`: never a failure.
#[track_caller]
pub fn note(kind: Note, what: &str, detail: &str, fields: &[Field<'_>]) {
    log_note(kind.level(), what, detail, fields, Location::caller());
}

#[cfg(test)]
mod tests {
    use {
        crate::fault::{Fault, Note, Quiet, note, quiet, report, warn},
        std::{
            io::{Read, pipe},
            sync::Arc,
        },
        tracing_subscriber::{filter::LevelFilter, fmt, util::SubscriberInitExt},
    };

    /// The lines `emit` writes, as `tracing`'s plain formatter shows them,
    /// without the code that wrote each: they go into a pipe the test reads
    /// once the subscriber is gone.
    fn logged(emit: impl FnOnce()) -> Vec<String> {
        let (mut reader, writer) = pipe().unwrap();
        let guard = fmt()
            .with_max_level(LevelFilter::TRACE)
            .with_ansi(false)
            .without_time()
            .with_writer(Arc::new(writer))
            .finish()
            .set_default();

        emit();
        drop(guard);

        let mut text = String::new();

        reader.read_to_string(&mut text).unwrap();

        text.lines()
            .map(|line| line.trim_start().split(" at=").next().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn each_kind_of_line_goes_at_the_level_its_kind_calls_for() {
        let fault = Fault {
            what: "save failed".to_owned(),
            why: "disk full".to_owned(),
            next: Some("free some space".to_owned()),
        };
        let lines = logged(|| {
            report(&fault, &[("attempt", &3)]);
            warn(&fault, &[]);
            note(Note::State, "listening", "port open", &[("port", &8080)]);
            note(Note::Said, "git said", "nothing to commit", &[]);
            note(Note::Timing, "saved", "took 3ms", &[]);
        });

        assert_eq!(
            lines,
            [
                r#"ERROR logbook: save failed why=disk full next="free some space" fields="attempt=3""#,
                r#"WARN logbook: save failed why=disk full next="free some space""#,
                r#"INFO logbook: listening detail="port open" fields="port=8080""#,
                r#"INFO logbook: git said detail="nothing to commit""#,
                r#"DEBUG logbook: saved detail="took 3ms""#,
            ]
        );
    }

    #[test]
    fn quiet_hands_back_a_success_and_logs_a_failure_with_its_reason() {
        let mut values = Vec::new();
        let lines = logged(|| {
            values.push(quiet(Quiet::Tidy, "remove the temporary", Ok::<_, &str>(5)));
            values.push(quiet(Quiet::Gone, "tell the client", Err("broken pipe")));
        });

        assert_eq!(values, [Some(5), None]);
        assert_eq!(
            lines,
            [
                r#"DEBUG logbook: a failure kept quiet step="tell the client" error=broken pipe reason="no one is left to tell""#
            ]
        );
    }
}
