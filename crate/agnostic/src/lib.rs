//! Effectful shared code: what the surfaces share that does I/O, such as
//! the logging setup each `main` calls. Decisions over plain values belong
//! in `pure`, which this crate depends on.

#![cfg_attr(
    test,
    allow(
        clippy::panic_in_result_fn,
        clippy::string_slice,
        reason = "tests assert inside Result-returning functions and slice known fixtures"
    )
)]
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        clippy::missing_assert_message,
        reason = "tests build fixtures with std writes, probes and children, and assert plainly"
    )
)]

pub mod observability;
