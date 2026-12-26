//! Code actions for headlock documents.

use std::collections::HashMap;

use headlock_syntax::parse;
use jiff::civil::Date;
use tower_lsp_server::ls_types::{CodeAction, CodeActionKind, TextEdit, Uri, WorkspaceEdit};

use crate::document::Document;
use crate::position::range;

pub const UPDATE_METADATA: CodeActionKind = CodeActionKind::new("source.updateMetadata.headlock");

/// Offers to set `modified` to `today` once the document has been edited.
pub fn update_metadata(doc: &Document, uri: &Uri, today: Date) -> Option<CodeAction> {
    if !doc.edited {
        return None;
    }

    let modified = parse(&doc.text).frontmatter.ok()?.modified?;
    if modified.value? == today {
        return None;
    }
    let edit = TextEdit::new(range(&doc.text, modified.span), today.to_string());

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

pub fn is_stamped(text: &str, today: Date) -> bool {
    parse(text)
        .frontmatter
        .is_ok_and(|frontmatter| frontmatter.modified.is_some_and(|m| m.value == Some(today)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use tower_lsp_server::ls_types::Range;

    const TODAY: Date = date(2026, 1, 20);

    fn doc(text: &str, edited: bool) -> Document {
        Document {
            text: text.into(),
            edited,
        }
    }

    /// Applies the offered action to a document that has been edited.
    fn stamp(text: &str) -> Option<String> {
        let uri: Uri = "file:///2026-01.md".parse().unwrap();
        let action = update_metadata(&doc(text, true), &uri, TODAY)?;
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
        assert!(is_stamped(&stamped, TODAY));
    }

    #[test]
    fn unedited_document_is_not_stamped() {
        let uri: Uri = "file:///2026-01.md".parse().unwrap();
        let doc = doc("+++\nmodified = 2026-01-15\n+++\n", false);
        assert!(update_metadata(&doc, &uri, TODAY).is_none());
        assert!(!is_stamped(&doc.text, TODAY));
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
