//! Terminal colour theme for semantic tokens: whether a stream is coloured,
//! and which colour each token and level takes.

use crate::observability::level::LogLevel;

const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";
const GREEN: &str = "\x1b[32m";
const BLUE: &str = "\x1b[34m";
const MAGENTA: &str = "\x1b[35m";
const CYAN: &str = "\x1b[36m";

/// Semantic paint token for log and CLI presentation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Token {
    Primary,
    Accent,
    Secondary,
    Heading,
    Section,
    Label,
    Command,
    Success,
    Warning,
    Failure,
    Value,
    Path,
    Bullet,
    Muted,
    Context,
    Marker,
}

/// Whether a writer should emit ANSI colour sequences.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Theme {
    colours: bool,
}

/// What a stream's colour is decided from: `RUST_LOG_STYLE`, whether
/// `NO_COLOR` is set, and whether the stream is a terminal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capability<'style> {
    pub log_style: Option<&'style str>,
    pub no_color: bool,
    pub terminal: bool,
}

struct Style {
    weight: &'static str,
    colour: &'static str,
}

impl Theme {
    /// The theme `capability` calls for: `RUST_LOG_STYLE=always` or `never`
    /// decides on its own; otherwise `NO_COLOR` turns colour off, and a
    /// terminal turns it on.
    #[must_use]
    pub fn for_capability(capability: Capability<'_>) -> Self {
        let colours = match capability.log_style {
            Some("always") => true,
            Some("never") => false,
            _ => !capability.no_color && capability.terminal,
        };

        Self { colours }
    }

    /// Build a theme from an explicit colour flag (e.g. writer ANSI support).
    #[must_use]
    pub const fn ansi(colours: bool) -> Self {
        Self { colours }
    }

    /// Whether this theme emits ANSI colour sequences.
    #[must_use]
    pub const fn colours(self) -> bool {
        self.colours
    }

    /// Paint `text` with the style bound to `token`.
    pub fn paint(self, token: Token, text: impl AsRef<str>) -> String {
        let text = text.as_ref();

        if !self.colours {
            return text.to_owned();
        }

        let style = style_for(token);

        format!("{}{}{text}{RESET}", style.weight, style.colour)
    }

    /// Render `level` in capitals at a fixed width, coloured when enabled.
    #[must_use]
    pub fn level(self, level: LogLevel) -> String {
        let text = level.as_str().to_ascii_uppercase();

        if !self.colours {
            return format!("{text:<5}");
        }

        format!("{}{text:<5}{RESET}", level_colour(level))
    }
}

const fn style_for(token: Token) -> Style {
    match token {
        Token::Primary => Style {
            weight: "",
            colour: "",
        },
        Token::Accent | Token::Bullet | Token::Context => Style {
            weight: "",
            colour: CYAN,
        },
        Token::Secondary | Token::Command | Token::Success | Token::Value => Style {
            weight: "",
            colour: GREEN,
        },
        Token::Heading => Style {
            weight: BOLD,
            colour: CYAN,
        },
        Token::Section => Style {
            weight: BOLD,
            colour: BLUE,
        },
        Token::Warning | Token::Path => Style {
            weight: "",
            colour: YELLOW,
        },
        Token::Failure => Style {
            weight: "",
            colour: RED,
        },
        Token::Label | Token::Marker => Style {
            weight: BOLD,
            colour: "",
        },
        Token::Muted => Style {
            weight: DIM,
            colour: "",
        },
    }
}

const fn level_colour(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Error => RED,
        LogLevel::Warn => YELLOW,
        LogLevel::Info => GREEN,
        LogLevel::Debug => BLUE,
        LogLevel::Trace => MAGENTA,
    }
}

#[cfg(test)]
mod tests {
    use crate::observability::{
        level::LogLevel,
        theme::{Capability, Theme, Token},
    };

    #[test]
    fn the_log_style_decides_alone_else_no_color_then_the_terminal() {
        let cases = [
            (Some("always"), true, false, true),
            (Some("never"), false, true, false),
            (None, false, true, true),
            (Some("auto"), false, true, true),
            (None, true, true, false),
            (None, false, false, false),
        ];

        for (log_style, no_color, terminal, colours) in cases {
            let capability = Capability {
                log_style,
                no_color,
                terminal,
            };

            assert_eq!(
                Theme::for_capability(capability).colours(),
                colours,
                "{capability:?}"
            );
        }
    }

    #[test]
    fn a_coloured_theme_wraps_text_in_its_tokens_style_and_a_plain_one_leaves_it() {
        let plain = Theme::ansi(false);
        let coloured = Theme::ansi(true);
        let cases = [
            (plain.paint(Token::Heading, "np"), "np"),
            (coloured.paint(Token::Primary, "np"), "np\x1b[0m"),
            (coloured.paint(Token::Accent, "np"), "\x1b[36mnp\x1b[0m"),
            (
                coloured.paint(Token::Heading, "np"),
                "\x1b[1m\x1b[36mnp\x1b[0m",
            ),
            (coloured.paint(Token::Muted, "np"), "\x1b[2mnp\x1b[0m"),
            (plain.level(LogLevel::Warn), "WARN "),
            (coloured.level(LogLevel::Error), "\x1b[31mERROR\x1b[0m"),
            (coloured.level(LogLevel::Info), "\x1b[32mINFO \x1b[0m"),
            (coloured.level(LogLevel::Trace), "\x1b[35mTRACE\x1b[0m"),
        ];

        for (painted, expected) in cases {
            assert_eq!(painted, expected);
        }
    }
}
