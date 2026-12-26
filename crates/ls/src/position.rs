use std::ops;

use tower_lsp_server::ls_types::{Position, Range};

/// Converts a byte range into `text` to a zero-based UTF-16 range.
pub fn range(text: &str, span: ops::Range<usize>) -> Range {
    Range::new(position(text, span.start), position(text, span.end))
}

#[allow(clippy::cast_possible_truncation)]
fn position(text: &str, offset: usize) -> Position {
    let before = &text[..offset];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = before.matches('\n').count();
    let column = before[line_start..].encode_utf16().count();
    Position::new(line as u32, column as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_columns_in_utf16_units() {
        let text = "a\nあ𠮷b\n";
        assert_eq!(position(text, 0), Position::new(0, 0));
        assert_eq!(
            position(text, text.find('𠮷').unwrap()),
            Position::new(1, 1)
        );
        assert_eq!(position(text, text.find('b').unwrap()), Position::new(1, 3));
        assert_eq!(position(text, text.len()), Position::new(2, 0));
    }
}
