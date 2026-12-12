//! Whether a stream gets colour: the environment and the terminal, read here
//! and decided by `pure`'s [`Theme`].

use {
    pure::observability::theme::{Capability, Theme},
    std::{
        env::{var, var_os},
        io::{IsTerminal, stderr, stdout},
    },
};

/// Destination stream used to decide whether ANSI colour is appropriate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stream {
    Stdout,
    Stderr,
}

/// The theme for `stream`, from `RUST_LOG_STYLE`, `NO_COLOR` and whether the
/// stream is a terminal.
#[must_use]
pub fn for_stream(stream: Stream) -> Theme {
    let log_style = var("RUST_LOG_STYLE").ok();
    let terminal = match stream {
        Stream::Stdout => stdout().is_terminal(),
        Stream::Stderr => stderr().is_terminal(),
    };

    Theme::for_capability(Capability {
        log_style: log_style.as_deref(),
        no_color: var_os("NO_COLOR").is_some(),
        terminal,
    })
}
