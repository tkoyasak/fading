use std::fmt::Write;

use jiff::{ToSpan, civil::Date};

/// Body of a day without content. It keeps the blank lines through formatters.
pub const PLACEHOLDER: &str = "<!-- -->";

/// Writes the file for the month containing `month`, one entry per day.
pub fn render_month(
    month: Date,
    created: Date,
    modified: Date,
    mut body: impl FnMut(Date) -> String,
) -> String {
    let start = month.first_of_month();
    let id = start.strftime("%Y-%m");
    let mut out = format!("+++\nid = \"{id}\"\ncreated = {created}\nmodified = {modified}\n+++\n");

    for date in start.series(1.days()).take(start.days_in_month() as usize) {
        let _ = write!(out, "\n###### {}\n\n{}\n", heading_text(date), body(date));
    }

    out
}

/// The text of a day's heading, such as `2026-01-14 Wed`.
pub fn heading_text(date: Date) -> String {
    date.strftime("%Y-%m-%d %a").to_string()
}
