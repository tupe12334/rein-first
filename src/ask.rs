//! Finds a plain text question that asks the user to let the agent act.

/// Lower case openings of such a question.
const OPENINGS: [&str; 7] = [
    "may i",
    "shall i",
    "should i",
    "can i",
    "want me to",
    "do you want me to",
    "would you like me to",
];

/// True when a line holds one of [`OPENINGS`] with a question mark after it.
/// An opening counts only at the start of a clause, so a question the agent
/// asks itself, such as "why can I not build?", does not.
// shortcut: English only, and fixed openings; use a model if asks slip past.
pub fn asks_user(reply: &str) -> bool {
    reply.to_lowercase().lines().any(|line| {
        OPENINGS.iter().any(|opening| {
            line.match_indices(opening).any(|(at, _)| {
                starts_clause(&line[..at]) && asks_after(&line[at + opening.len()..])
            })
        })
    })
}

/// True when the text before an opening ends no word: it is empty or ends
/// with punctuation.
fn starts_clause(before: &str) -> bool {
    !before.trim_end().ends_with(char::is_alphanumeric)
}

/// True when `rest` goes on after a whole word and holds a question mark.
fn asks_after(rest: &str) -> bool {
    rest.starts_with([' ', '?']) && rest.contains('?')
}
