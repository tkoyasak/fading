use std::sync::Arc;

/// An open document.
#[derive(Debug, Clone)]
pub struct Document {
    pub text: Arc<str>,
    /// Whether the text was edited since `modified` last held the current date.
    pub edited: bool,
}
