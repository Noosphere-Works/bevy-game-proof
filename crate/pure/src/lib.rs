//! Pure shared code: the decisions the surfaces and `agnostic` share.
//!
//! Nothing here does I/O or reads a clock, randomness, the environment, a
//! thread or a mutable global. What varies enters as a value, and what acts
//! leaves as one, for `agnostic` or a surface to carry out. This crate's
//! `clippy.toml` bans the calls that would break that, and every other crate
//! depends on this one, never the reverse.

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

pub mod fault;
pub mod observability;
