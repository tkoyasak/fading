use std::ops::Range;

use jiff::civil::Date;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde::Deserialize;
use toml::Spanned;
use toml::value::Datetime;

/// A parsed month file. Every span is a byte range into the source.
#[derive(Debug)]
pub struct Journal<'a> {
    source: &'a str,
    pub frontmatter: Result<Frontmatter, FrontmatterError>,
    pub headings: Vec<Heading<'a>>,
}

#[derive(Debug)]
pub struct Frontmatter {
    /// The text between the `+++` lines.
    pub span: Range<usize>,
    pub id: Option<Field<String>>,
    /// The value is `None` when it has no date part, as in `10:00:00`.
    pub created: Option<Field<Option<Date>>>,
    pub modified: Option<Field<Option<Date>>>,
}

#[derive(Debug)]
pub struct Field<T> {
    pub value: T,
    pub span: Range<usize>,
}

#[derive(Debug)]
pub enum FrontmatterError {
    Missing,
    Toml { message: String, span: Range<usize> },
}

#[derive(Debug)]
pub struct Heading<'a> {
    pub level: u8,
    pub text: &'a str,
    pub span: Range<usize>,
    /// Whether the heading sits inside a quote or a list.
    nested: bool,
}

/// A day heading and everything up to the next h6.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub date: Date,
    /// One-based line number of the heading.
    pub line: usize,
    pub body: &'a str,
}

pub fn parse(source: &str) -> Journal<'_> {
    let (frontmatter, body_start) = match split_frontmatter(source) {
        Some((span, body_start)) => (parse_frontmatter(source, span), body_start),
        None => (Err(FrontmatterError::Missing), 0),
    };

    Journal {
        source,
        frontmatter,
        headings: parse_headings(source, body_start),
    }
}

impl<'a> Journal<'a> {
    pub fn entries(&self) -> impl Iterator<Item = Entry<'a>> {
        let days: Vec<_> = self
            .headings
            .iter()
            .filter(|heading| heading.level == 6 && !heading.nested)
            .collect();

        (0..days.len()).filter_map(move |i| {
            let heading = days[i];
            let end = days
                .get(i + 1)
                .map_or(self.source.len(), |next| next.span.start);

            Some(Entry {
                date: heading.date()?,
                line: self.source[..heading.span.start].matches('\n').count() + 1,
                body: &self.source[heading.span.end..end],
            })
        })
    }
}

impl Heading<'_> {
    /// The leading `YYYY-MM-DD`, whatever follows it.
    pub fn date(&self) -> Option<Date> {
        self.text.get(..10)?.parse().ok()
    }
}

/// Finds the text between the `+++` lines and the offset after the closing one.
fn split_frontmatter(source: &str) -> Option<(Range<usize>, usize)> {
    let mut lines = source.split_inclusive('\n');
    let is_fence = |line: &str| line.trim_end() == "+++";

    let start = lines.next().filter(|line| is_fence(line))?.len();
    let mut end = start;
    for line in lines {
        if is_fence(line) {
            return Some((start..end, end + line.len()));
        }
        end += line.len();
    }
    None
}

fn parse_frontmatter(source: &str, span: Range<usize>) -> Result<Frontmatter, FrontmatterError> {
    #[derive(Deserialize)]
    struct Raw {
        id: Option<Spanned<String>>,
        created: Option<Spanned<Datetime>>,
        modified: Option<Spanned<Datetime>>,
    }

    fn field<T, U>(offset: usize, raw: Spanned<T>, convert: impl Fn(T) -> U) -> Field<U> {
        let Range { start, end } = raw.span();
        Field {
            value: convert(raw.into_inner()),
            span: offset + start..offset + end,
        }
    }

    let offset = span.start;
    let raw: Raw =
        toml::from_str(&source[span.clone()]).map_err(|error| FrontmatterError::Toml {
            message: error.message().to_string(),
            span: error.span().map_or(span.clone(), |error_span| {
                visible(source, offset + error_span.start..offset + error_span.end)
            }),
        })?;

    Ok(Frontmatter {
        span,
        id: raw.id.map(|raw| field(offset, raw, |id| id)),
        created: raw.created.map(|raw| field(offset, raw, calendar_date)),
        modified: raw.modified.map(|raw| field(offset, raw, calendar_date)),
    })
}

/// `toml` reports some errors as an empty span, which an editor cannot underline.
fn visible(source: &str, span: Range<usize>) -> Range<usize> {
    let next = source[span.start..].chars().next();
    let width = next.filter(|c| *c != '\n').map_or(0, char::len_utf8);
    span.start..span.end.max(span.start + width)
}

#[allow(clippy::cast_possible_wrap)]
fn calendar_date(datetime: Datetime) -> Option<Date> {
    let date = datetime.date?;
    Date::new(date.year as i16, date.month as i8, date.day as i8).ok()
}

fn parse_headings(source: &str, body_start: usize) -> Vec<Heading<'_>> {
    let mut headings = Vec::new();
    let mut depth = 0usize;
    let mut text: Option<Range<usize>> = None;

    for (event, range) in Parser::new(&source[body_start..]).into_offset_iter() {
        let range = body_start + range.start..body_start + range.end;
        match event {
            Event::Start(Tag::Heading { .. }) => text = None,
            Event::End(TagEnd::Heading(level)) => {
                let trimmed = source[range.clone()].trim_end().len();
                headings.push(Heading {
                    level: level as u8,
                    text: text.take().map_or("", |text| &source[text]),
                    span: range.start..range.start + trimmed,
                    nested: depth > 0,
                });
            }
            Event::Start(Tag::BlockQuote(_) | Tag::Item) => depth += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => depth -= 1,
            _ => {
                text = Some(match text {
                    Some(text) => text.start.min(range.start)..text.end.max(range.end),
                    None => range,
                });
            }
        }
    }

    headings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PLACEHOLDER, render_month};
    use jiff::civil::date;
    use proptest::prelude::*;

    fn headings(source: &str) -> Vec<(u8, &str)> {
        parse(source)
            .headings
            .iter()
            .map(|heading| (heading.level, heading.text))
            .collect()
    }

    fn entries(source: &str) -> Vec<(Date, usize, &str)> {
        parse(source)
            .entries()
            .map(|entry| (entry.date, entry.line, entry.body.trim()))
            .collect()
    }

    #[test]
    fn field_spans_point_into_the_source() {
        let source =
            "+++\n# メモ\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 10:00:00\n+++\n";
        let frontmatter = parse(source).frontmatter.unwrap();

        let id = frontmatter.id.unwrap();
        assert_eq!(id.value, "2026-01");
        assert_eq!(&source[id.span], "\"2026-01\"");

        let created = frontmatter.created.unwrap();
        assert_eq!(created.value, Some(date(2026, 1, 1)));
        assert_eq!(&source[created.span], "2026-01-01");

        let modified = frontmatter.modified.unwrap();
        assert_eq!(modified.value, None);
        assert_eq!(&source[modified.span], "10:00:00");
    }

    #[test]
    fn frontmatter_needs_both_fences_at_the_top() {
        for source in [
            "",
            "# Hello\n",
            "\n+++\nid = \"x\"\n+++\n",
            "+++\nid = \"x\"\n",
        ] {
            assert!(
                matches!(parse(source).frontmatter, Err(FrontmatterError::Missing)),
                "{source:?}"
            );
        }
        assert!(parse("+++\r\nid = \"x\"\r\n+++\r\n").frontmatter.is_ok());
    }

    #[test]
    fn toml_error_span_points_into_the_source() {
        let source = "+++\nid = \"あ\" x\n+++\n";
        let Err(FrontmatterError::Toml { span, .. }) = parse(source).frontmatter else {
            panic!("expected a TOML error");
        };
        assert_eq!(&source[span], "x");
    }

    #[test]
    fn finds_atx_and_setext_headings_outside_code() {
        let source = "+++\nid = \"x\"\n+++\n\n###### 2026-01-14 Wed\n\n気分\n---\n\n```\n# code\n```\n\n> ## `quoted` *x*\n\n######\n";
        assert_eq!(
            headings(source),
            [
                (6, "2026-01-14 Wed"),
                (2, "気分"),
                (2, "`quoted` *x*"),
                (6, "")
            ]
        );
    }

    #[test]
    fn finds_headings_when_the_frontmatter_is_broken() {
        assert_eq!(headings("+++\nid = \n+++\n# x\n"), [(1, "x")]);
        assert_eq!(headings("# x\n"), [(1, "x")]);
    }

    #[test]
    fn entry_runs_to_the_next_h6() {
        let source = "+++\n+++\n\n###### 2026-01-14 Wed\n\nあ\n\n# x\n\n```\n###### 2026-01-15 Thu\n```\n\n###### later\n\nignored\n\n###### 2026-01-16\n";
        assert_eq!(
            entries(source),
            [
                (
                    date(2026, 1, 14),
                    4,
                    "あ\n\n# x\n\n```\n###### 2026-01-15 Thu\n```"
                ),
                (date(2026, 1, 16), 18, ""),
            ]
        );
    }

    #[test]
    fn quoted_heading_does_not_start_an_entry() {
        let source = "###### 2026-01-14 Wed\n\n> ###### 2026-01-15 Thu\n";
        assert_eq!(
            entries(source),
            [(date(2026, 1, 14), 1, "> ###### 2026-01-15 Thu")]
        );
    }

    mod strategies {
        use super::*;

        pub(super) fn day() -> impl Strategy<Value = Date> {
            (0i64..=100_000).prop_map(|offset| date(1900, 1, 1) + jiff::Span::new().days(offset))
        }

        /// Fragments that open, close or nest the constructs the parser tracks.
        pub(super) fn markdown() -> impl Strategy<Value = String> {
            prop::collection::vec(
                prop_oneof![
                    Just("+++\n"),
                    Just("id = \"あ\"\n"),
                    Just("modified = 2026-01-01"),
                    Just("###### 2026-01-14 Wed"),
                    Just("###### "),
                    Just("# 𠮷"),
                    Just("---\n"),
                    Just("```\n"),
                    Just("> "),
                    Just("- "),
                    Just("<!-- -->"),
                    Just("あ"),
                    Just("\r\n"),
                    Just("\n"),
                    Just("\n\n"),
                ],
                0..30,
            )
            .prop_map(|fragments| fragments.concat())
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn prop_every_span_is_a_valid_slice(source in strategies::markdown()) {
            let journal = parse(&source);
            for heading in &journal.headings {
                prop_assert!(source.get(heading.span.clone()).is_some());
            }
            for entry in journal.entries() {
                prop_assert!(source.contains(entry.body));
            }
            match journal.frontmatter {
                Ok(frontmatter) => prop_assert!(source.get(frontmatter.span).is_some()),
                Err(FrontmatterError::Toml { span, .. }) => {
                    prop_assert!(source.get(span).is_some());
                }
                Err(FrontmatterError::Missing) => {}
            }
        }

        #[test]
        fn prop_rendered_month_parses_back(month in strategies::day(), today in strategies::day()) {
            let source = render_month(month, today, today, |_| PLACEHOLDER.to_string());
            let journal = parse(&source);

            let days: Vec<_> = journal.entries().map(|entry| entry.date).collect();
            prop_assert_eq!(days.len(), month.days_in_month() as usize);
            prop_assert_eq!(days[0], month.first_of_month());
            prop_assert_eq!(days[days.len() - 1], month.last_of_month());

            let frontmatter = journal.frontmatter.unwrap();
            prop_assert_eq!(frontmatter.id.unwrap().value, month.strftime("%Y-%m").to_string());
            prop_assert_eq!(frontmatter.modified.unwrap().value, Some(today));
        }
    }
}
