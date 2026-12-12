//! Compact causal identities for spans and ordinary events: the run's
//! counter and alphabet, encoded by `pure`.

use {
    pure::observability::identity::{LogIdentity, encode_log_id, seed, shuffled_alphabet},
    std::{
        process::id,
        sync::{
            OnceLock,
            atomic::{AtomicU64, Ordering},
        },
    },
    time::OffsetDateTime,
    tracing::Subscriber,
    tracing_subscriber::{
        fmt::{FmtContext, FormatFields},
        registry::LookupSpan,
    },
};

static NEXT_LOG_ID: AtomicU64 = AtomicU64::new(0);
static LOG_ID_ALPHABET: OnceLock<Vec<u8>> = OnceLock::new();

/// Return or assign the identity for the current span.
pub fn current_span_identity<S, N>(context: &FmtContext<'_, S, N>) -> Option<LogIdentity>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    let scope = context.event_scope()?;
    let spans = scope.from_root().collect::<Vec<_>>();
    let mut previous_id = None;
    let mut current = None;

    for span in spans {
        let identity = {
            let extensions = span.extensions();

            extensions.get::<LogIdentity>().cloned()
        }
        .unwrap_or_else(|| {
            let identity = LogIdentity {
                id: next_log_id(),
                parent: previous_id.clone(),
            };

            span.extensions_mut().insert(identity.clone());

            identity
        });

        previous_id = Some(identity.id.clone());
        current = Some(identity);
    }

    current
}

/// Assign a fresh identity to a standalone event under the current span.
pub fn event_identity(parent: Option<&LogIdentity>) -> LogIdentity {
    LogIdentity {
        id: next_log_id(),
        parent: parent.map(|identity| identity.id.clone()),
    }
}

/// Assign a fresh head identity when no span scope is available.
pub fn root_identity() -> LogIdentity {
    LogIdentity {
        id: next_log_id(),
        parent: None,
    }
}

fn next_log_id() -> String {
    encode_log_id(
        NEXT_LOG_ID.fetch_add(1, Ordering::Relaxed),
        log_id_alphabet(),
    )
}

fn log_id_alphabet() -> &'static [u8] {
    LOG_ID_ALPHABET
        .get_or_init(|| shuffled_alphabet(log_id_seed()))
        .as_slice()
}

fn log_id_seed() -> u64 {
    let marker = 0_u8;
    let now = OffsetDateTime::now_utc();

    seed(
        (&raw const marker).expose_provenance(),
        now.unix_timestamp_nanos().unsigned_abs(),
        id(),
    )
}

#[cfg(test)]
mod tests {
    use {
        crate::observability::identity::{log_id_alphabet, next_log_id},
        pure::observability::identity::shuffled_alphabet,
    };

    #[test]
    fn ids_differ_and_use_the_digits_of_an_alphabet_shuffled_for_this_run() {
        let alphabet = log_id_alphabet();
        let ids = [next_log_id(), next_log_id()];

        // A fixed seed would shuffle the same way on every run.
        assert_ne!(alphabet, shuffled_alphabet(0));
        assert_ne!(alphabet, shuffled_alphabet(1));
        assert_ne!(ids[0], ids[1]);

        for id in ids {
            assert!(
                id.len() >= 3 && id.bytes().all(|digit| alphabet.contains(&digit)),
                "{id}"
            );
        }
    }
}
