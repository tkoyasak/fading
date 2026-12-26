/// An open document.
#[derive(Debug)]
pub struct Document {
    pub text: String,
    /// Whether the text was edited since `modified` last held the current date.
    pub edited: bool,
}
