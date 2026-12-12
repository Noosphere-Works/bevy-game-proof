//! The tracing side of the log line: each event's parts, gathered from
//! tracing and rendered by `pure`'s [`Line`].

use {
    crate::observability::{
        field::event_fields,
        identity::{current_span_identity, event_identity, root_identity},
        level::level_from_tracing,
        source::current_source,
    },
    pure::observability::{
        format::{EventKind, Line},
        source::line_source,
        theme::Theme,
    },
    std::fmt::Result as FormatResult,
    time::OffsetDateTime,
    tracing::{Event, Subscriber},
    tracing_subscriber::{
        fmt::{FmtContext, FormatEvent, FormatFields, FormattedFields, format::Writer},
        registry::LookupSpan,
    },
};

/// Formats each tracing event as one themed observability line.
pub struct SourceEventFormat;

impl<S, N> FormatEvent<S, N> for SourceEventFormat
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    fn format_event(
        &self,
        context: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> FormatResult {
        let theme = Theme::ansi(writer.has_ansi_escapes());
        let fields = event_fields(event);
        let span = current_span_identity(context);
        let kind = EventKind::of(fields.message.as_deref());
        let source = line_source(
            fields.at.as_deref(),
            current_source(context),
            event.metadata().target(),
        );
        let identity = match kind {
            EventKind::SpanEnter | EventKind::SpanClose => span.unwrap_or_else(root_identity),
            EventKind::Event => event_identity(span.as_ref()),
        };
        let span_fields = kind
            .shows_span_fields()
            .then(|| span_fields(context))
            .flatten();
        let line = Line {
            time: OffsetDateTime::now_utc(),
            level: level_from_tracing(event.metadata().level()),
            identity: &identity,
            source: &source,
            kind,
            message: fields.message.as_deref(),
            fields: &fields.fields,
            span_fields: span_fields.as_deref(),
        };

        writeln!(writer, "{}", line.render(theme))
    }
}

/// The fields of the innermost span in scope, as tracing rendered them, when
/// it recorded any.
fn span_fields<S, N>(context: &FmtContext<'_, S, N>) -> Option<String>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    let span = context.event_scope()?.from_root().last()?;
    let extensions = span.extensions();
    let rendered = extensions
        .get::<FormattedFields<N>>()
        .filter(|fields| !fields.is_empty())
        .map(|fields| fields.fields.clone());

    drop(extensions);

    rendered
}
