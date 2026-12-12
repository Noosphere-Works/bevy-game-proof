//! The semantic log line: what one event prints, in which colours.

use {
    crate::observability::{
        identity::LogIdentity,
        level::LogLevel,
        theme::{Theme, Token},
    },
    logbook::{FIELDS, named},
    time::OffsetDateTime,
};

/// What an event marks: a span opening or closing, or an event of its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventKind {
    SpanEnter,
    SpanClose,
    Event,
}

/// A field an event records beside its message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EventField {
    pub name: String,
    pub value: String,
}

/// Everything one log line shows.
#[derive(Clone, Debug)]
pub struct Line<'line> {
    pub time: OffsetDateTime,
    pub level: LogLevel,
    pub identity: &'line LogIdentity,
    pub source: &'line str,
    pub kind: EventKind,
    pub message: Option<&'line str>,
    pub fields: &'line [EventField],
    /// The fields of the span an enter event opens, as tracing rendered them.
    pub span_fields: Option<&'line str>,
}

impl EventKind {
    /// The kind of an event with `message`: tracing announces a span's
    /// opening and closing as events whose message is `enter` or `close`.
    #[must_use]
    pub fn of(message: Option<&str>) -> Self {
        match message {
            Some("enter") => Self::SpanEnter,
            Some("close") => Self::SpanClose,
            _ => Self::Event,
        }
    }

    /// Whether the line shows the fields of the span the event opens.
    #[must_use]
    pub const fn shows_span_fields(self) -> bool {
        matches!(self, Self::SpanEnter)
    }

    const fn marker(self) -> &'static str {
        match self {
            Self::SpanEnter => "▶",
            Self::SpanClose => "◀",
            Self::Event => "•",
        }
    }
}

impl Line<'_> {
    /// The line as `theme` paints it, without its line break.
    #[must_use]
    pub fn render(&self, theme: Theme) -> String {
        let mut line = theme.paint(Token::Muted, timestamp(self.time));

        line.push(' ');
        line.push_str(&theme.level(self.level));
        line.push(' ');
        line.push_str(&identity(theme, self.identity));
        line.push(' ');
        line.push_str(&theme.paint(Token::Context, format!("[{}]", self.source)));
        line.push(' ');
        line.push_str(&theme.paint(Token::Marker, self.kind.marker()));
        line.push_str(&self.event_fields(theme));

        if let Some(span_fields) = self.span_fields.filter(|_| self.kind.shows_span_fields()) {
            line.push(' ');
            line.push_str(span_fields);
        }

        line
    }

    /// The message of an event of its own, then its fields.
    fn event_fields(&self, theme: Theme) -> String {
        let mut text = String::new();

        if let Some(message) = self.message.filter(|_| self.kind == EventKind::Event) {
            text.push(' ');
            text.push_str(&theme.paint(Token::Primary, message));
        }

        if !self.fields.is_empty() {
            text.push(' ');
            text.push_str(&theme.paint(Token::Muted, "|"));
        }

        for field in self.fields {
            text.push(' ');
            text.push_str(&theme.paint(Token::Accent, &field.name));
            text.push_str(&theme.paint(Token::Muted, "="));
            text.push_str(&theme.paint(Token::Secondary, &field.value));
        }

        text
    }
}

/// The named fields `text` carries, each a field of its own, in the order
/// the log's writer wrote them, when `field` is the one it carries them in.
#[must_use]
pub fn named_fields(field: &str, text: &str) -> Option<Vec<EventField>> {
    (field == FIELDS).then(|| {
        named(text)
            .into_iter()
            .map(|(name, value)| EventField {
                name: name.to_owned(),
                value: value.to_owned(),
            })
            .collect()
    })
}

/// `time` in UTC to the nanosecond, as each line starts.
#[must_use]
pub fn timestamp(time: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:09}Z",
        time.year(),
        u8::from(time.month()),
        time.day(),
        time.hour(),
        time.minute(),
        time.second(),
        time.nanosecond()
    )
}

/// The identity column: the id, then its parent or the mark of a head.
fn identity(theme: Theme, identity: &LogIdentity) -> String {
    let id = theme.paint(Token::Muted, &identity.id);

    identity.parent.as_deref().map_or_else(
        || {
            format!(
                "{id} •{:width$}",
                "",
                width = identity.id.len().saturating_add(1)
            )
        },
        |parent| format!("{id} ↳ {}", theme.paint(Token::Muted, parent)),
    )
}

#[cfg(test)]
mod tests {
    use {
        crate::observability::{
            format::{EventField, EventKind, Line, named_fields},
            identity::LogIdentity,
            level::LogLevel,
            theme::Theme,
        },
        time::{Date, Month},
    };

    #[test]
    fn tracing_marks_a_span_opening_and_closing_by_its_message() {
        let cases = [
            (Some("enter"), EventKind::SpanEnter),
            (Some("close"), EventKind::SpanClose),
            (Some("listening"), EventKind::Event),
            (None, EventKind::Event),
        ];

        for (message, kind) in cases {
            assert_eq!(EventKind::of(message), kind, "{message:?}");
        }
    }

    #[test]
    fn a_line_shows_an_events_message_and_fields_and_an_opening_spans_fields() {
        let time = Date::from_calendar_date(2026, Month::January, 2)
            .unwrap()
            .with_hms_nano(3, 4, 5, 6)
            .unwrap()
            .assume_utc();
        let head = LogIdentity {
            id: "abc".to_owned(),
            parent: None,
        };
        let child = LogIdentity {
            id: "abd".to_owned(),
            parent: Some("abc".to_owned()),
        };
        let port = named_fields("fields", "port=8080").unwrap();
        let line = |level, identity, kind, message, fields| Line {
            time,
            level,
            identity,
            source: "api::serve",
            kind,
            message,
            fields,
            span_fields: Some("port=8080"),
        };
        let cases = [
            (
                line(
                    LogLevel::Info,
                    &head,
                    EventKind::Event,
                    Some("listening"),
                    &port,
                ),
                "INFO  abc •     [api::serve] • listening | port=8080",
            ),
            (
                line(LogLevel::Warn, &child, EventKind::Event, None, &[]),
                "WARN  abd ↳ abc [api::serve] •",
            ),
            (
                line(
                    LogLevel::Debug,
                    &child,
                    EventKind::SpanEnter,
                    Some("enter"),
                    &[],
                ),
                "DEBUG abd ↳ abc [api::serve] ▶ port=8080",
            ),
            (
                line(
                    LogLevel::Trace,
                    &child,
                    EventKind::SpanClose,
                    Some("close"),
                    &port,
                ),
                "TRACE abd ↳ abc [api::serve] ◀ | port=8080",
            ),
        ];

        for (line, shown) in cases {
            assert_eq!(
                line.render(Theme::ansi(false)),
                format!("2026-01-02T03:04:05.000000006Z {shown}"),
                "{line:?}"
            );
        }
    }

    #[test]
    fn named_fields_read_back_in_order_with_quoted_values_whole() {
        let text = r#"issue_key=DT-1234 note="a b=c" quote="say \"hi\"" empty="" attempt=3"#;
        let fields = named_fields("fields", text).unwrap();
        let pairs = fields
            .iter()
            .map(|EventField { name, value }| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>();

        assert_eq!(named_fields("detail", text), None);

        assert_eq!(
            pairs,
            [
                ("issue_key", "DT-1234"),
                ("note", r#""a b=c""#),
                ("quote", r#""say \"hi\"""#),
                ("empty", r#""""#),
                ("attempt", "3"),
            ]
        );
    }
}
