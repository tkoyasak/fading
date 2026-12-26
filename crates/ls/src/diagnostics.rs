use headlock_lint::{Finding, Severity, lint};
use headlock_syntax::parse;
use tower_lsp_server::ls_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Uri};

use crate::position::range;

pub const DIAGNOSTIC_SOURCE: &str = "headlock";

pub fn diagnose(text: &str, uri: &Uri) -> Vec<Diagnostic> {
    let path = uri.to_file_path();
    let file_stem = path
        .as_deref()
        .and_then(|path| path.file_stem()?.to_str())
        .unwrap_or_default();

    lint(&parse(text), file_stem)
        .into_iter()
        .map(|finding| to_diagnostic(finding, text))
        .collect()
}

fn to_diagnostic(finding: Finding, text: &str) -> Diagnostic {
    Diagnostic {
        range: range(text, finding.span),
        severity: Some(match finding.rule.severity() {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
        }),
        code: Some(NumberOrString::String(finding.rule.code().to_string())),
        source: Some(DIAGNOSTIC_SOURCE.to_string()),
        message: finding.message,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower_lsp_server::ls_types::{Position, Range};

    #[test]
    fn finding_becomes_a_diagnostic_at_its_utf16_range() {
        let uri = "file:///entries/2026-01.md".parse().unwrap();
        let text = "+++\nid = \"2026-01\"\ncreated = 2026-01-16\nmodified = 2026-01-15\n+++\n\n> 𠮷\n> # あ\n";
        let diagnostics = diagnose(text, &uri);

        let summary: Vec<_> = diagnostics
            .iter()
            .map(|d| (d.code.clone().unwrap(), d.severity.unwrap(), d.range))
            .collect();
        assert_eq!(
            summary,
            [
                (
                    NumberOrString::String("created-after-modified".to_string()),
                    DiagnosticSeverity::WARNING,
                    Range::new(Position::new(2, 10), Position::new(2, 20)),
                ),
                (
                    NumberOrString::String("invalid-heading-level".to_string()),
                    DiagnosticSeverity::ERROR,
                    Range::new(Position::new(7, 2), Position::new(7, 5)),
                ),
            ]
        );
    }

    #[test]
    fn file_stem_is_percent_decoded() {
        let uri = "file:///entries/%32026-01.md".parse().unwrap();
        let text = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n";
        assert!(diagnose(text, &uri).is_empty());
    }
}
