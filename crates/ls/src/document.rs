//! Document representation with tree-sitter parsing.

use std::cell::RefCell;
use std::sync::Arc;

use tower_lsp_server::ls_types::{Position, Range};
use tree_sitter_md::{MarkdownParser, MarkdownTree};

thread_local! {
    static PARSER: RefCell<MarkdownParser> = RefCell::new(MarkdownParser::default());
}

#[derive(Debug, Clone)]
pub struct Document {
    modified: bool,
    text: Arc<str>,
    tree: Option<Arc<MarkdownTree>>,
}

impl Document {
    pub fn new(modified: bool, text: &str) -> Self {
        let tree = PARSER.with(|parser| parser.borrow_mut().parse(text.as_bytes(), None));

        Self {
            modified,
            text: Arc::from(text),
            tree: tree.map(Arc::new),
        }
    }

    #[must_use]
    pub fn modified(&self) -> bool {
        self.modified
    }

    pub fn clear_modified(&mut self) {
        self.modified = false;
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn tree(&self) -> Option<&MarkdownTree> {
        self.tree.as_deref()
    }

    #[must_use]
    pub fn frontmatter(&self) -> Option<(String, Range)> {
        let tree = self.tree.as_ref()?;
        let root = tree.block_tree().root_node();
        let node = root.child(0)?;

        if node.kind() != "plus_metadata" {
            return None;
        }

        let end_row = node.end_position().row.saturating_sub(1);
        let text = self
            .text
            .split_inclusive('\n')
            .take(end_row)
            .skip(1)
            .collect();

        #[allow(clippy::cast_possible_truncation)]
        let range = Range::new(Position::new(1, 0), Position::new(end_row as u32, 0));

        Some((text, range))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_document_frontmatter() {
        let doc = Document::new(
            false,
            "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n\nContent",
        );
        let (fm, _) = doc.frontmatter().unwrap();
        assert!(fm.contains("id = \"2026-01\""));
        assert!(fm.contains("created = 2026-01-01"));
        assert!(fm.contains("modified = 2026-01-15"));
    }

    #[test]
    fn test_document_frontmatter_none_without_plus_metadata() {
        let doc = Document::new(false, "# Hello\n\nNo frontmatter.");
        assert!(doc.frontmatter().is_none());
    }

    #[test]
    fn test_document_frontmatter_none_unclosed() {
        let doc = Document::new(false, "+++\nid = \"test\"\n# No closing");
        assert!(doc.frontmatter().is_none());
    }
}
