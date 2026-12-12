//! The log's one writer: the only code of this project that calls
//! `tracing`'s event macros.
//!
//! It takes plain values, so `pure` calls it and names nothing of
//! `tracing`; `agnostic` and the surfaces write through `pure::fault`, which
//! picks the level from the kind of line, and a library calls this crate.
//! A failure reported goes at error, a warning (a failure the run continues
//! past) at warn, a note at info or debug by its [`Level`], a failure kept
//! quiet at debug. Every line names the code that wrote it (`at`), since its
//! target is this crate's.
//!
//! A failure, a warning and a note take named fields beside their fixed
//! ones: `key=value` pairs the caller names, such as `issue_key=DT-1234`.
//! `tracing` fixes a field's name at each call site, so a name the caller
//! picks can't be a field of its own: the pairs travel in one field,
//! [`FIELDS`], as `key=value` text, and [`named`] reads them back, so the
//! writer and the line's readers share one grammar.
//!
//! The crate holds the writer alone because clippy judges a disallowed
//! macro at the crate's root, not at the item that calls it: an allow on a
//! module or a function is never seen, so the sanction stands at this root
//! and covers this writer and nothing else. It exposes functions, never
//! macros: a macro of this crate expanded in another would be judged there.

#![expect(
    clippy::disallowed_macros,
    reason = "logbook is the one writer of the log; clippy judges this lint only at the crate's \
              root, and this crate holds the writer alone"
)]

use {
    std::{fmt::Display, panic::Location},
    tracing::{debug, error, info, warn},
};

/// The target of every line this crate writes: its module path. The
/// subscriber's filter enables the log by this name, so the two share one
/// spelling.
pub const TARGET: &str = module_path!();

/// The field that carries a line's named fields, as `key=value` pairs
/// joined by a space.
pub const FIELDS: &str = "fields";

/// A named field: the caller's key, and its value as the line shows it.
pub type Field<'field> = (&'field str, &'field dyn Display);

/// How loud a note is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Level {
    /// A change of state, or what another program said.
    Info,
    /// How long a step took.
    Debug,
}

/// Write a failure: `what` failed `why`, with `next` when there is
/// something to say, and `fields`, reported by the code at `at`.
pub fn fault(what: &str, why: &str, next: Option<&str>, fields: &[Field<'_>], at: &Location<'_>) {
    let named = named_text(fields);

    error!(why = %why, next, { FIELDS } = named.as_deref(), at = %at, "{what}");
}

/// Write a warning: `what` failed `why` and the run goes on, with `next`
/// when there is something to say, and `fields`, by the code at `at`.
pub fn warning(what: &str, why: &str, next: Option<&str>, fields: &[Field<'_>], at: &Location<'_>) {
    let named = named_text(fields);

    warn!(why = %why, next, { FIELDS } = named.as_deref(), at = %at, "{what}");
}

/// Write the failure `error` of `step`, kept quiet for `reason`, at `at`.
pub fn quiet(reason: &str, step: &str, error: &dyn Display, at: &Location<'_>) {
    debug!(step, %error, reason, at = %at, "a failure kept quiet");
}

/// Write `what`, with `detail` and `fields`, at `level`, at `at`.
pub fn note(level: Level, what: &str, detail: &str, fields: &[Field<'_>], at: &Location<'_>) {
    let named = named_text(fields);

    match level {
        Level::Info => info!(detail, { FIELDS } = named.as_deref(), at = %at, "{what}"),
        Level::Debug => debug!(detail, { FIELDS } = named.as_deref(), at = %at, "{what}"),
    }
}

/// The named fields in the text of a [`FIELDS`] field, in the order they
/// were written: each key, and its value as the line shows it, quoted when
/// it was.
#[must_use]
pub fn named(text: &str) -> Vec<(&str, &str)> {
    let mut pairs = Vec::new();
    let mut rest = text;

    while let Some((key, after)) = rest.split_once('=') {
        let (value, tail) = after
            .split_at_checked(value_length(after))
            .unwrap_or((after, ""));

        pairs.push((key, value));
        rest = tail.strip_prefix(' ').unwrap_or(tail);
    }

    pairs
}

/// `fields` as one [`FIELDS`] value, when there are any. A key keeps its
/// ASCII letters, digits, `_`, `.` and `-`, and any other character becomes
/// `_`; a value that is empty or holds a space, a control character, `=`,
/// `"` or `\` is quoted and escaped as Rust writes a string, so [`named`]
/// reads every pair back as it was written.
fn named_text(fields: &[Field<'_>]) -> Option<String> {
    (!fields.is_empty()).then(|| {
        fields
            .iter()
            .map(|(key, value)| format!("{}={}", key_text(key), value_text(&value.to_string())))
            .collect::<Vec<_>>()
            .join(" ")
    })
}

fn key_text(key: &str) -> String {
    let key = key
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-') {
                character
            }
            else {
                '_'
            }
        })
        .collect::<String>();

    if key.is_empty() { "_".to_owned() } else { key }
}

fn value_text(value: &str) -> String {
    let ambiguous = value.is_empty() ||
        value.chars().any(|character| {
            character.is_whitespace() ||
                character.is_control() ||
                matches!(character, '=' | '"' | '\\')
        });

    if ambiguous {
        format!("{value:?}")
    }
    else {
        value.to_owned()
    }
}

/// The length of the value `text` starts with: to its closing quote when it
/// is quoted, else to the next space.
fn value_length(text: &str) -> usize {
    if !text.starts_with('"') {
        return text.find(' ').unwrap_or(text.len());
    }

    let mut escaped = false;

    for (index, character) in text.char_indices().skip(1) {
        match (escaped, character) {
            (true, _) => escaped = false,
            (false, '\\') => escaped = true,
            (false, '"') => return index.saturating_add(1),
            (false, _) => {}
        }
    }

    text.len()
}

#[cfg(test)]
mod tests {
    use {
        crate::{Field, Level, fault, named, named_text, note, quiet, warning},
        std::{
            io::{Read, pipe},
            panic::Location,
            sync::Arc,
        },
        tracing::subscriber::with_default,
        tracing_subscriber::{filter::LevelFilter, fmt},
    };

    /// Named fields as a caller passes them, their text, and the pairs read
    /// back from it.
    type Case<'case> = (
        &'case [Field<'case>],
        Option<&'case str>,
        &'case [(&'case str, &'case str)],
    );

    /// The lines `emit` writes, as `tracing`'s plain formatter shows them:
    /// they go into a pipe the test reads once the subscriber is gone.
    fn logged(emit: impl FnOnce()) -> String {
        let (mut reader, writer) = pipe().unwrap();
        let subscriber = fmt()
            .with_max_level(LevelFilter::TRACE)
            .with_ansi(false)
            .without_time()
            .with_writer(Arc::new(writer))
            .finish();

        with_default(subscriber, emit);

        let mut text = String::new();

        reader.read_to_string(&mut text).unwrap();

        text
    }

    #[test]
    fn named_fields_travel_as_one_text_and_read_back_as_written() {
        let cases: [Case<'_>; 4] = [
            (&[], None, &[]),
            (
                &[("issue.key-1", &"DT-1234"), ("attempt", &3)],
                Some("issue.key-1=DT-1234 attempt=3"),
                &[("issue.key-1", "DT-1234"), ("attempt", "3")],
            ),
            (
                &[("odd key/é", &"x"), ("", &"y")],
                Some("odd_key__=x _=y"),
                &[("odd_key__", "x"), ("_", "y")],
            ),
            (
                &[
                    ("note", &"a b"),
                    ("bell", &"\u{7}"),
                    ("sum", &"a=b"),
                    ("quote", &r#"say "hi""#),
                    ("path", &r"C:\tmp"),
                    ("empty", &""),
                ],
                Some(
                    r#"note="a b" bell="\u{7}" sum="a=b" quote="say \"hi\"" path="C:\\tmp" empty="""#,
                ),
                &[
                    ("note", r#""a b""#),
                    ("bell", r#""\u{7}""#),
                    ("sum", r#""a=b""#),
                    ("quote", r#""say \"hi\"""#),
                    ("path", r#""C:\\tmp""#),
                    ("empty", r#""""#),
                ],
            ),
        ];

        for (fields, text, pairs) in cases {
            assert_eq!(named_text(fields).as_deref(), text, "the text of {pairs:?}");
            assert_eq!(
                named(text.unwrap_or_default()),
                pairs,
                "the pairs in {text:?}"
            );
        }
    }

    #[test]
    fn each_writer_writes_one_line_at_its_level_with_its_fields() {
        let at = Location::caller();
        let text = logged(|| {
            fault(
                "save failed",
                "disk full",
                Some("free some space"),
                &[("attempt", &3)],
                at,
            );
            warning("retry failed", "timeout", None, &[], at);
            quiet("tidying", "remove the temporary", &"gone", at);
            note(
                Level::Info,
                "listening",
                "port open",
                &[("port", &8080)],
                at,
            );
            note(Level::Debug, "saved", "took 3ms", &[], at);
        });
        let lines = [
            format!(
                r#"ERROR logbook: save failed why=disk full next="free some space" fields="attempt=3" at={at}"#
            ),
            format!("WARN logbook: retry failed why=timeout at={at}"),
            format!(
                r#"DEBUG logbook: a failure kept quiet step="remove the temporary" error=gone reason="tidying" at={at}"#
            ),
            format!(r#"INFO logbook: listening detail="port open" fields="port=8080" at={at}"#),
            format!(r#"DEBUG logbook: saved detail="took 3ms" at={at}"#),
        ];

        assert_eq!(
            text.lines().map(str::trim_start).collect::<Vec<_>>(),
            lines,
            "{text}"
        );
    }
}
