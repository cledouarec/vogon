//! Diagnostics: stable codes, levels, lint configuration and rendering.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use miette::{GraphicalReportHandler, LabeledSpan, Severity, SourceCode};

use crate::source::{SourceFile, Sources, Span};

macro_rules! codes {
    ($($code:ident: $summary:literal,)*) => {
        /// Stable diagnostic code. `E` codes are errors, `W` codes are warnings.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Code {
            $(#[doc = $summary] $code,)*
        }

        impl Code {
            /// Every code, in order.
            pub const ALL: &[Code] = &[$(Code::$code,)*];

            /// The code as written in diagnostics and in the manifest (`E0101`).
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Code::$code => stringify!($code),)*
                }
            }

            /// One-line description of the code.
            pub fn summary(self) -> &'static str {
                match self {
                    $(Code::$code => $summary,)*
                }
            }
        }
    };
}

codes! {
    E0001: "Manifest missing or invalid.",
    E0002: "Unsupported format version.",
    E0003: "YAML syntax error.",
    E0004: "Unknown field, missing field or wrong type.",
    E0005: "Description file not found.",
    E0006: "Invalid id format.",
    E0101: "Unresolved reference.",
    E0102: "Duplicate id.",
    E0103: "Reference to an element of the wrong kind.",
    E0104: "Task or activity contained by more than one parent.",
    E0105: "Unknown dependency alias.",
    E0106: "Cycle in dependencies.",
    E0201: "Cycle in forward links.",
    E0202: "Forward link between non-sibling elements.",
    E0203: "Feedback or rework link to an element that is not upstream.",
    E0301: "Task without a responsible role.",
    E0302: "Role holding more than one letter on a task.",
    E0303: "`support` used with the RACI model.",
    E0401: "Approved element referencing a draft or review element.",
    E0501: "Tailoring operation targeting an element absent from the base process.",
    E0502: "Removed or replaced element still linked.",
    E0503: "Cycle in `extends`.",
    E0504: "Several operations targeting the same element.",
    W0101: "Library element (role, work product, guidance) never referenced.",
    W0102: "Task or activity not contained by any process.",
    W0201: "Task consuming a work product that no upstream task produces.",
    W0202: "Work product produced but never consumed.",
    W0401: "Reference to a deprecated element.",
}

impl Code {
    /// Level of a diagnostic with this code before any lint configuration.
    pub fn default_level(self) -> Level {
        if self.as_str().starts_with('W') {
            Level::Warning
        } else {
            Level::Error
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Code {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Code::ALL
            .iter()
            .copied()
            .find(|code| code.as_str() == s)
            .ok_or(())
    }
}

/// Level of a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Information only.
    Note,
    /// Probable mistake; configurable in the manifest.
    Warning,
    /// The workspace is invalid.
    Error,
}

/// Configured level of a warning, from the `lints` section of the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LintLevel {
    /// The warning is not reported.
    Allow,
    /// The warning is reported as a warning (default).
    Warn,
    /// The warning is reported as an error.
    Deny,
}

/// Lint configuration: a level per warning code.
///
/// Only warning codes can be configured: errors can never be downgraded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lints {
    levels: BTreeMap<Code, LintLevel>,
}

impl Lints {
    /// Sets the level of a warning code. Returns `false`, and changes
    /// nothing, when `code` is not a warning.
    pub fn set(&mut self, code: Code, level: LintLevel) -> bool {
        if code.default_level() != Level::Warning {
            return false;
        }
        self.levels.insert(code, level);
        true
    }

    /// Configured level of a code, if any.
    pub fn get(&self, code: Code) -> Option<LintLevel> {
        self.levels.get(&code).copied()
    }

    /// Applies the configuration to diagnostics: allowed warnings are
    /// dropped, denied warnings become errors, and with `deny_warnings` every
    /// remaining warning becomes an error. Errors and notes are unchanged.
    pub fn apply(&self, diagnostics: Vec<Diagnostic>, deny_warnings: bool) -> Vec<Diagnostic> {
        diagnostics
            .into_iter()
            .filter_map(|mut diagnostic| {
                if diagnostic.level != Level::Warning {
                    return Some(diagnostic);
                }
                match self.get(diagnostic.code) {
                    Some(LintLevel::Allow) => return None,
                    Some(LintLevel::Deny) => diagnostic.level = Level::Error,
                    Some(LintLevel::Warn) | None if deny_warnings => {
                        diagnostic.level = Level::Error;
                    }
                    Some(LintLevel::Warn) | None => {}
                }
                Some(diagnostic)
            })
            .collect()
    }
}

/// A located message attached to a diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Location in a source file.
    pub span: Span,
    /// Text shown next to the location.
    pub message: String,
}

/// A problem found in a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    code: Code,
    level: Level,
    message: String,
    label: Option<Label>,
    help: Option<String>,
}

impl Diagnostic {
    /// A diagnostic at the default level of its code, without location.
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            level: code.default_level(),
            message: message.into(),
            label: None,
            help: None,
        }
    }

    /// Attaches the location of the problem.
    #[must_use]
    pub fn with_label(mut self, span: Span, message: impl Into<String>) -> Self {
        self.label = Some(Label {
            span,
            message: message.into(),
        });
        self
    }

    /// Attaches a hint on how to fix the problem.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Stable code.
    pub fn code(&self) -> Code {
        self.code
    }

    /// Level, after lint configuration when applied.
    pub fn level(&self) -> Level {
        self.level
    }

    /// Main message.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Location of the problem, if any.
    pub fn label(&self) -> Option<&Label> {
        self.label.as_ref()
    }

    /// Hint on how to fix the problem, if any.
    pub fn help(&self) -> Option<&str> {
        self.help.as_deref()
    }
}

/// Number of errors and warnings in a list of diagnostics.
pub fn count(diagnostics: &[Diagnostic]) -> (usize, usize) {
    let errors = diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .count();
    let warnings = diagnostics
        .iter()
        .filter(|d| d.level == Level::Warning)
        .count();
    (errors, warnings)
}

/// Renders diagnostics, one report after the other.
pub fn render(
    diagnostics: &[Diagnostic],
    sources: &Sources,
    handler: &GraphicalReportHandler,
) -> String {
    let mut out = String::new();
    for diagnostic in diagnostics {
        let report = Report {
            diagnostic,
            source: diagnostic
                .label
                .as_ref()
                .map(|l| sources.get(l.span.source)),
        };
        if handler.render_report(&mut out, &report).is_err() {
            // miette fails only on a span outside its file, which would be a
            // bug in Vogon; fall back to the message rather than losing it.
            out.push_str(&format!(
                "vogon::{}: {}\n",
                diagnostic.code, diagnostic.message
            ));
        }
    }
    out
}

/// A diagnostic bound to its source file, for miette.
struct Report<'a> {
    diagnostic: &'a Diagnostic,
    source: Option<&'a SourceFile>,
}

impl fmt::Debug for Report<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.diagnostic, f)
    }
}

impl fmt::Display for Report<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.diagnostic.message)
    }
}

impl std::error::Error for Report<'_> {}

impl miette::Diagnostic for Report<'_> {
    fn code<'b>(&'b self) -> Option<Box<dyn fmt::Display + 'b>> {
        Some(Box::new(format!("vogon::{}", self.diagnostic.code)))
    }

    fn severity(&self) -> Option<Severity> {
        Some(match self.diagnostic.level {
            Level::Error => Severity::Error,
            Level::Warning => Severity::Warning,
            Level::Note => Severity::Advice,
        })
    }

    fn help<'b>(&'b self) -> Option<Box<dyn fmt::Display + 'b>> {
        self.diagnostic
            .help
            .as_ref()
            .map(|h| Box::new(h) as Box<dyn fmt::Display>)
    }

    fn source_code(&self) -> Option<&dyn SourceCode> {
        self.source.map(|s| s as &dyn SourceCode)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        let label = self.diagnostic.label.as_ref()?;
        let message = (!label.message.is_empty()).then(|| label.message.clone());
        Some(Box::new(std::iter::once(LabeledSpan::new(
            message,
            label.span.offset,
            label.span.len,
        ))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning() -> Diagnostic {
        Diagnostic::new(Code::W0202, "w")
    }

    fn levels(diagnostics: &[Diagnostic]) -> Vec<(Code, Level)> {
        diagnostics.iter().map(|d| (d.code, d.level)).collect()
    }

    #[test]
    fn codes_round_trip_through_their_text() {
        for code in Code::ALL {
            assert_eq!(code.as_str().parse::<Code>(), Ok(*code));
        }
        assert_eq!("E9999".parse::<Code>(), Err(()));
        assert_eq!("e0001".parse::<Code>(), Err(()));
    }

    #[test]
    fn default_level_follows_the_code_prefix() {
        assert_eq!(Code::E0101.default_level(), Level::Error);
        assert_eq!(Code::W0101.default_level(), Level::Warning);
    }

    #[test]
    fn errors_cannot_be_configured() {
        let mut lints = Lints::default();
        assert!(!lints.set(Code::E0101, LintLevel::Allow));
        assert_eq!(lints.get(Code::E0101), None);
    }

    #[test]
    fn allow_drops_the_warning() {
        let mut lints = Lints::default();
        lints.set(Code::W0202, LintLevel::Allow);
        assert!(lints.apply(vec![warning()], true).is_empty());
    }

    #[test]
    fn deny_turns_the_warning_into_an_error() {
        let mut lints = Lints::default();
        lints.set(Code::W0202, LintLevel::Deny);
        let out = lints.apply(vec![warning(), Diagnostic::new(Code::W0101, "w")], false);
        assert_eq!(
            levels(&out),
            [(Code::W0202, Level::Error), (Code::W0101, Level::Warning)]
        );
    }

    #[test]
    fn deny_warnings_turns_every_remaining_warning_into_an_error() {
        let mut lints = Lints::default();
        lints.set(Code::W0202, LintLevel::Warn);
        let out = lints.apply(vec![warning(), Diagnostic::new(Code::W0101, "w")], true);
        assert_eq!(
            levels(&out),
            [(Code::W0202, Level::Error), (Code::W0101, Level::Error)]
        );
    }

    #[test]
    fn errors_and_notes_are_never_changed() {
        let mut note = warning();
        note.level = Level::Note;
        let out = Lints::default().apply(vec![Diagnostic::new(Code::E0101, "e"), note], true);
        assert_eq!(
            levels(&out),
            [(Code::E0101, Level::Error), (Code::W0202, Level::Note)]
        );
    }

    #[test]
    fn count_separates_errors_and_warnings() {
        let out = vec![Diagnostic::new(Code::E0101, "e"), warning(), warning()];
        assert_eq!(count(&out), (1, 2));
    }
}
