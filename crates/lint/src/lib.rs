//! Rules for headlock month files, independent of any editor protocol.

use std::ops::Range;

use headlock_syntax::{Field, Frontmatter, FrontmatterError, Heading, Journal, heading_text};
use jiff::civil::Date;

/// A rule violation. The span is a byte range into the source.
#[derive(Debug)]
pub struct Finding {
    pub rule: Rule,
    pub span: Range<usize>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    MissingFrontmatter,
    InvalidToml,
    MissingField,
    InvalidIdFormat,
    IdFilenameMismatch,
    InvalidDate,
    CreatedAfterModified,
    InvalidHeadingLevel,
    InvalidHeadingFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Rule {
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingFrontmatter => "missing-frontmatter",
            Self::InvalidToml => "invalid-toml",
            Self::MissingField => "missing-field",
            Self::InvalidIdFormat => "invalid-id-format",
            Self::IdFilenameMismatch => "id-filename-mismatch",
            Self::InvalidDate => "invalid-date",
            Self::CreatedAfterModified => "created-after-modified",
            Self::InvalidHeadingLevel => "invalid-heading-level",
            Self::InvalidHeadingFormat => "invalid-heading-format",
        }
    }

    pub fn severity(self) -> Severity {
        match self {
            Self::CreatedAfterModified => Severity::Warning,
            _ => Severity::Error,
        }
    }
}

/// Checks a month file whose name without the extension is `file_stem`.
pub fn lint(journal: &Journal, file_stem: &str) -> Vec<Finding> {
    let mut findings = Vec::new();

    match &journal.frontmatter {
        Ok(frontmatter) => {
            check_required_fields(frontmatter, &mut findings);
            check_id(frontmatter, file_stem, &mut findings);
            check_dates(frontmatter, &mut findings);
        }
        Err(error) => findings.push(frontmatter_finding(error)),
    }
    for heading in &journal.headings {
        findings.extend(check_heading(heading));
    }

    findings
}

fn frontmatter_finding(error: &FrontmatterError) -> Finding {
    match error {
        FrontmatterError::Missing => Finding {
            rule: Rule::MissingFrontmatter,
            span: 0..0,
            message: "Missing frontmatter: document must start with a `+++` block".to_string(),
        },
        FrontmatterError::Toml { message, span } => Finding {
            rule: Rule::InvalidToml,
            span: span.clone(),
            message: format!("Invalid TOML: {message}"),
        },
    }
}

fn check_required_fields(frontmatter: &Frontmatter, findings: &mut Vec<Finding>) {
    let missing = [
        ("id", frontmatter.id.is_none()),
        ("created", frontmatter.created.is_none()),
        ("modified", frontmatter.modified.is_none()),
    ];
    for (name, _) in missing.into_iter().filter(|(_, missing)| *missing) {
        findings.push(Finding {
            rule: Rule::MissingField,
            span: frontmatter.span.clone(),
            message: format!("Missing required field: `{name}`"),
        });
    }
}

fn check_id(frontmatter: &Frontmatter, file_stem: &str, findings: &mut Vec<Finding>) {
    let Some(Field { value: id, span }) = &frontmatter.id else {
        return;
    };

    if id.len() != 7 || format!("{id}-01").parse::<Date>().is_err() {
        findings.push(Finding {
            rule: Rule::InvalidIdFormat,
            span: span.clone(),
            message: format!("Invalid id format: expected YYYY-MM, got `{id}`"),
        });
    }
    if id != file_stem {
        findings.push(Finding {
            rule: Rule::IdFilenameMismatch,
            span: span.clone(),
            message: format!("ID `{id}` does not match filename (expected `{file_stem}`)"),
        });
    }
}

fn check_dates(frontmatter: &Frontmatter, findings: &mut Vec<Finding>) {
    for (name, field) in [
        ("created", &frontmatter.created),
        ("modified", &frontmatter.modified),
    ] {
        if let Some(Field { value: None, span }) = field {
            findings.push(Finding {
                rule: Rule::InvalidDate,
                span: span.clone(),
                message: format!("Invalid date format for `{name}`: expected YYYY-MM-DD"),
            });
        }
    }

    if let (Some(created), Some(modified)) = (&frontmatter.created, &frontmatter.modified)
        && let (Some(from), Some(to)) = (created.value, modified.value)
        && from > to
    {
        findings.push(Finding {
            rule: Rule::CreatedAfterModified,
            span: created.span.clone(),
            message: format!("Creation date ({from}) is after modification date ({to})"),
        });
    }
}

fn check_heading(heading: &Heading) -> Option<Finding> {
    let (rule, message) = if heading.level != 6 {
        (
            Rule::InvalidHeadingLevel,
            "Only h6 headings (######) are allowed".to_string(),
        )
    } else if heading.date().map(heading_text).as_deref() != Some(heading.text) {
        (
            Rule::InvalidHeadingFormat,
            format!(
                "Invalid heading format: expected `YYYY-MM-DD Day`, got `{}`",
                heading.text
            ),
        )
    } else {
        return None;
    };

    Some(Finding {
        rule,
        span: heading.span.clone(),
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use headlock_syntax::{PLACEHOLDER, parse, render_month};
    use jiff::civil::date;

    const FRONTMATTER: &str =
        "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n\n";

    /// Asserts the rules a file named `2026-01.md` breaks and the text each one marks.
    #[track_caller]
    fn check(source: &str, expected: &[(Rule, &str)]) {
        let actual: Vec<_> = lint(&parse(source), "2026-01")
            .into_iter()
            .map(|finding| (finding.rule, &source[finding.span]))
            .collect();
        assert_eq!(actual, expected, "{source}");
    }

    #[track_caller]
    fn check_frontmatter(fields: &str, expected: &[(Rule, &str)]) {
        check(&format!("+++\n{fields}+++\n"), expected);
    }

    #[track_caller]
    fn check_body(body: &str, expected: &[(Rule, &str)]) {
        check(&format!("{FRONTMATTER}{body}"), expected);
    }

    #[test]
    fn valid_file_has_no_findings() {
        check_body(
            "###### 2026-01-14 Wed\n\n本文\n\n###### 2026-01-15 Thu\n\n<!-- -->\n",
            &[],
        );
        check_body("```\n# comment\n```\n", &[]);
        check(&FRONTMATTER.replace('\n', "\r\n"), &[]);
    }

    #[test]
    fn rendered_month_has_no_findings() {
        for month in 1..=12 {
            let start = date(2028, month, 1);
            let source = render_month(start, start, start, |_| PLACEHOLDER.to_string());
            let findings = lint(&parse(&source), &format!("2028-{month:02}"));
            assert!(findings.is_empty(), "{findings:?}");
        }
    }

    #[test]
    fn missing_frontmatter() {
        check("", &[(Rule::MissingFrontmatter, "")]);
        check("本文\n", &[(Rule::MissingFrontmatter, "")]);
    }

    #[test]
    fn invalid_toml() {
        check_frontmatter("id = \"あ\" x\n", &[(Rule::InvalidToml, "x")]);
        check_frontmatter(
            "id = \"2026-01\"\ncreated = \"2026-01-01\"\nmodified = 2026-01-15\n",
            &[(Rule::InvalidToml, "\"2026-01-01\"")],
        );
    }

    #[test]
    fn missing_field() {
        let fields = "id = \"2026-01\"\nmodified = 2026-01-15\n";
        check_frontmatter(fields, &[(Rule::MissingField, fields)]);
        check_frontmatter("", &[(Rule::MissingField, ""); 3]);
    }

    #[test]
    fn invalid_id_format() {
        for id in ["2026", "2026-13", "2026-1", "January"] {
            let quoted = format!("\"{id}\"");
            check_frontmatter(
                &format!("id = {quoted}\ncreated = 2026-01-01\nmodified = 2026-01-15\n"),
                &[
                    (Rule::InvalidIdFormat, &quoted),
                    (Rule::IdFilenameMismatch, &quoted),
                ],
            );
        }
    }

    #[test]
    fn id_filename_mismatch() {
        check_frontmatter(
            "id = \"2026-02\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n",
            &[(Rule::IdFilenameMismatch, "\"2026-02\"")],
        );
    }

    #[test]
    fn invalid_date() {
        check_frontmatter(
            "id = \"2026-01\"\ncreated = 10:00:00\nmodified = 2026-01-15\n",
            &[(Rule::InvalidDate, "10:00:00")],
        );
    }

    #[test]
    fn created_after_modified() {
        check_frontmatter(
            "id = \"2026-01\"\ncreated = 2026-01-16\nmodified = 2026-01-15\n",
            &[(Rule::CreatedAfterModified, "2026-01-16")],
        );
        check_frontmatter(
            "id = \"2026-01\"\ncreated = 2026-01-15\nmodified = 2026-01-15\n",
            &[],
        );
    }

    #[test]
    fn invalid_heading_level() {
        check_body(
            "# 2026-01-14 Wed\n",
            &[(Rule::InvalidHeadingLevel, "# 2026-01-14 Wed")],
        );
        check_body("気分\n---\n", &[(Rule::InvalidHeadingLevel, "気分\n---")]);
        check_body("> ## x\n", &[(Rule::InvalidHeadingLevel, "## x")]);
    }

    #[test]
    fn invalid_heading_format() {
        for heading in [
            "######",
            "###### memo",
            "###### 2026-01-14",
            "###### 2026-01-14 Thu",
            "###### 2026-01-14 wed",
            "###### 2026-02-30 Mon",
            "###### 2026-01-14 Wed memo",
        ] {
            check_body(
                &format!("{heading}\n"),
                &[(Rule::InvalidHeadingFormat, heading)],
            );
        }
    }

    #[test]
    fn broken_frontmatter_does_not_hide_heading_findings() {
        check(
            "# x\n",
            &[
                (Rule::MissingFrontmatter, ""),
                (Rule::InvalidHeadingLevel, "# x"),
            ],
        );
        check(
            "+++\nid = x\n+++\n\n# x\n",
            &[(Rule::InvalidToml, "x"), (Rule::InvalidHeadingLevel, "# x")],
        );
    }
}
