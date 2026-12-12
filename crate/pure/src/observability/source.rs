//! The source a log line names: the code that wrote it, else the span or
//! target an event came from.

/// The field in which the log's writer names the code that wrote a line, as
/// `file:line:col`.
pub const AT_FIELD: &str = "at";

/// The source a line shows: the code that wrote it (`at`) when the line
/// names it, else the innermost span's path (`span`), else the event's
/// target.
#[must_use]
pub fn line_source(at: Option<&str>, span: Option<String>, target: &str) -> String {
    at.map(str::to_owned)
        .or(span)
        .unwrap_or_else(|| trim_crate_prefix(target).to_owned())
}

/// The path a span shows as its source: its name when that is already a
/// path, its target when the name repeats it, or the two joined.
#[must_use]
pub fn span_context_path(target: &str, name: &str) -> String {
    if name.contains("::") {
        trim_crate_prefix(name).to_owned()
    }
    else if target == name || target.ends_with(&format!("::{name}")) {
        target.to_owned()
    }
    else {
        format!("{target}::{name}")
    }
}

/// `target` without the shared crate's own prefix.
#[must_use]
pub fn trim_crate_prefix(target: &str) -> &str {
    target.strip_prefix("agnostic::").unwrap_or(target)
}

#[cfg(test)]
mod tests {
    use crate::observability::source::{line_source, span_context_path};

    #[test]
    fn a_line_names_its_writer_then_its_span_then_its_target() {
        let cases = [
            (
                Some("crate/api/src/main.rs:43:5"),
                Some("agnostic::serve"),
                "logbook",
                "crate/api/src/main.rs:43:5",
            ),
            (
                Some("crate/agnostic/src/observability/mod.rs:104:9"),
                None,
                "logbook",
                "crate/agnostic/src/observability/mod.rs:104:9",
            ),
            (None, Some("serve"), "tower_http::trace", "serve"),
            (None, None, "agnostic::observability", "observability"),
            (None, None, "tower_http::trace", "tower_http::trace"),
        ];

        for (at, span, target, expected) in cases {
            assert_eq!(
                line_source(at, span.map(str::to_owned), target),
                expected,
                "at {at:?}, span {span:?}, target {target}"
            );
        }
    }

    #[test]
    fn a_span_shows_its_path_naming_each_part_once() {
        let cases = [
            ("shop::api", "agnostic::serve::accept", "serve::accept"),
            ("shop::api", "api::accept", "api::accept"),
            ("serve", "serve", "serve"),
            ("shop::serve", "serve", "shop::serve"),
            ("shop::api", "serve", "shop::api::serve"),
        ];

        for (target, name, path) in cases {
            assert_eq!(span_context_path(target, name), path, "{target}, {name}");
        }
    }
}
