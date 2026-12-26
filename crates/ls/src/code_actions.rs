//! Code actions for headlock documents.

use std::collections::HashMap;
use std::ops::Range as ByteRange;

use jiff::civil::Date;
use serde::Deserialize;
use toml::Spanned;
use tower_lsp_server::ls_types::{
    CodeAction, CodeActionKind, Position, Range, TextEdit, Uri, WorkspaceEdit,
};

use crate::document::Document;
use crate::position::position;

pub const UPDATE_METADATA: CodeActionKind = CodeActionKind::new("source.updateMetadata.headlock");

/// Offers to set `modified` to `today` once the document has been edited.
pub fn update_metadata(doc: &Document, uri: &Uri, today: Date) -> Option<CodeAction> {
    if !doc.modified() {
        return None;
    }

    let (fm, fm_range) = doc.frontmatter()?;
    let span = stale_modified(&fm, today)?;
    let to_document = |offset| {
        let Position { line, character } = position(&fm, offset);
        Position::new(fm_range.start.line + line, character)
    };
    let range = Range::new(to_document(span.start), to_document(span.end));
    let edit = TextEdit::new(range, today.to_string());

    Some(CodeAction {
        title: "Update metadata".to_string(),
        kind: Some(UPDATE_METADATA),
        is_preferred: Some(true),
        edit: Some(WorkspaceEdit::new(HashMap::from([(
            uri.clone(),
            vec![edit],
        )]))),
        ..Default::default()
    })
}

pub fn is_stamped(doc: &Document, today: Date) -> bool {
    doc.frontmatter()
        .and_then(|(fm, _)| modified_field(&fm))
        .is_some_and(|(date, _)| date == today)
}

/// Returns the span of the `modified` value when it is not `today`.
fn stale_modified(fm: &str, today: Date) -> Option<ByteRange<usize>> {
    let (date, span) = modified_field(fm)?;
    (date != today).then_some(span)
}

#[allow(clippy::cast_possible_wrap)]
fn modified_field(fm: &str) -> Option<(Date, ByteRange<usize>)> {
    #[derive(Deserialize)]
    struct Metadata {
        modified: Spanned<toml::value::Datetime>,
    }

    let modified = toml::from_str::<Metadata>(fm).ok()?.modified;
    let date = modified.get_ref().date?;
    let date = Date::new(date.year as i16, date.month as i8, date.day as i8).ok()?;
    Some((date, modified.span()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const TODAY: Date = date(2026, 1, 20);

    /// Applies the offered action to a document that has been edited.
    fn stamp(text: &str) -> Option<String> {
        let uri: Uri = "file:///2026-01.md".parse().unwrap();
        let action = update_metadata(&Document::new(true, text), &uri, TODAY)?;
        let mut edits = action.edit.unwrap().changes.unwrap().remove(&uri).unwrap();
        assert_eq!(edits.len(), 1);
        let edit = edits.remove(0);

        let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
        let Range { start, end } = edit.range;
        assert_eq!(start.line, end.line);
        lines[start.line as usize].replace_range(
            start.character as usize..end.character as usize,
            &edit.new_text,
        );
        Some(lines.join("\n"))
    }

    #[test]
    fn stamping_replaces_only_the_modified_date() {
        let text = "+++\n# メモ\nid = \"2026-01\"\nmodified = 2026-01-15 # last\nmood = \"good\"\n+++\n\n本文 2026-01-15\n";
        let expected = "+++\n# メモ\nid = \"2026-01\"\nmodified = 2026-01-20 # last\nmood = \"good\"\n+++\n\n本文 2026-01-15\n";
        assert_eq!(stamp(text).as_deref(), Some(expected));
    }

    #[test]
    fn stamping_twice_changes_nothing() {
        let stamped = stamp("+++\nmodified = 2026-01-15\n+++\n").unwrap();
        assert_eq!(stamp(&stamped), None);
        assert!(is_stamped(&Document::new(true, &stamped), TODAY));
    }

    #[test]
    fn unedited_document_is_not_stamped() {
        let uri: Uri = "file:///2026-01.md".parse().unwrap();
        let doc = Document::new(false, "+++\nmodified = 2026-01-15\n+++\n");
        assert!(update_metadata(&doc, &uri, TODAY).is_none());
        assert!(!is_stamped(&doc, TODAY));
    }

    #[test]
    fn unreadable_modified_is_left_alone() {
        for text in [
            "No frontmatter.",
            "+++\ninvalid toml {{{\n+++\n",
            "+++\nid = \"2026-01\"\n+++\n",
            "+++\nmodified = \"2026-01-15\"\n+++\n",
            "+++\nmodified = 10:00:00\n+++\n",
        ] {
            assert_eq!(stamp(text), None, "{text}");
        }
    }
}
