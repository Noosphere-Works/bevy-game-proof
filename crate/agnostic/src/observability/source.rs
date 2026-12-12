use {
    pure::observability::source::{span_context_path, trim_crate_prefix},
    tracing::Subscriber,
    tracing_subscriber::{
        fmt::{FmtContext, FormatFields},
        registry::LookupSpan,
    },
};

pub fn current_source<S, N>(context: &FmtContext<'_, S, N>) -> Option<String>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    context
        .event_scope()?
        .from_root()
        .last()
        .map(|span| span_context_path(trim_crate_prefix(span.metadata().target()), span.name()))
}
