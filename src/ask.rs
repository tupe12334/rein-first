//! Finds a plain text question that asks the user to let the agent act.

/// Lower case openings of such a question.
const OPENINGS: [&str; 6] = [
    "may i ",
    "shall i ",
    "should i ",
    "can i ",
    "want me to ",
    "would you like me to ",
];

/// True when a line holds one of [`OPENINGS`] with a question mark after it.
// shortcut: English only, and fixed openings; use a model if asks slip past.
pub fn asks_user(reply: &str) -> bool {
    reply.to_lowercase().lines().any(|line| {
        OPENINGS.iter().any(|opening| {
            line.find(opening)
                .is_some_and(|at| line[at..].contains('?'))
        })
    })
}
