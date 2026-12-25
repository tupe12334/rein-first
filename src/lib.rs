//! Asks an agent once if it really needs the user, or if a rein program can do it.
//!
//! Call [`check`] from your own polyhook hook. The `rein-first` binary is a
//! ready hook that does only this.

mod ask;
mod blocker;
mod error;

use std::path::PathBuf;

use polyhook::types::{HookEvent, HookEventEvent, HookResponse};

pub use error::Error;

/// Tools that hand the work back to the user.
const USER_TOOLS: [&str; 2] = ["WrapUp", "AskUserQuestion"];

/// The step that both messages share.
macro_rules! gap_step {
    () => {
        "If no program fits, or a program has a gap, use a program to fix the gap, such as `gap-handler`."
    };
}

const MESSAGE: &str = concat!(
    "\
Do you really need the user, or can you manage with our rein programs?
Work with rein as much as possible:
1. Run `rein list` and use the program that fits.
2. ",
    gap_step!(),
    "
3. Only if you cannot fix the gap, let the user know: call this tool again and it will pass."
);

/// A plain text question cannot "call the tool again", and the next steps of
/// the agent must not read as an approval.
const STOP_MESSAGE: &str = concat!(
    "\
You are about to end the turn with a question for the user. This block approves nothing.
1. Run `rein list`. If a program covers the work, follow it (a code change: `code`, then `pr-handling`).
2. Do not skip a step or a gate of the program. Do not answer a permission prompt.
3. If a permission check or a gate denied an action, do not do it another way: tell the user.
4. ",
    gap_step!(),
    "
5. Only if you still need the user, ask again: the next stop passes."
);

/// Returns the block for the first time an agent is about to ask the user: a
/// `WrapUp` or `AskUserQuestion` call, or a turn that ends on a question such
/// as "may I push?". Returns `None` when this hook has nothing to say about the event.
///
/// # Errors
///
/// When the state folder cannot be used. Let the call pass then, or the agent
/// can never reach the user.
pub fn check(event: &HookEvent) -> Result<Option<HookResponse>, Error> {
    let message = if needs_user(event) {
        MESSAGE
    } else if asks_in_text(event) {
        STOP_MESSAGE
    } else {
        return Ok(None);
    };
    // Not `stop_hook_active`: another Stop hook that blocked earlier in the turn
    // sets it, and the question often comes after that. The blocker ends loops.
    let first = blocker::is_first_call(&state_dir()?, &blocker_key(event))?;
    Ok(first.then(|| HookResponse::block(message)))
}

fn needs_user(event: &HookEvent) -> bool {
    event.event == HookEventEvent::ToolBefore
        && event
            .tool
            .as_deref()
            .is_some_and(|tool| USER_TOOLS.contains(&tool))
}

fn asks_in_text(event: &HookEvent) -> bool {
    event.event == HookEventEvent::TurnStop && event.reply.as_deref().is_some_and(ask::asks_user)
}

/// A subagent shares the session id, so its call must not open the way for the
/// main agent.
fn blocker_key(event: &HookEvent) -> String {
    let agent = event.agent_id.as_deref().unwrap_or("main");
    format!("{}.{agent}", event.session_id)
}

// shortcut: copied from finished-line `src/marker.rs`, same rules and NoHome text; move to a shared crate when a third copy appears.
fn state_dir() -> Result<PathBuf, Error> {
    // The XDG spec says to ignore a relative path.
    let xdg = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let state = match xdg {
        Some(path) => path,
        None => std::env::home_dir()
            .ok_or(Error::NoHome)?
            .join(".local/state"),
    };
    Ok(state.join("rein-first"))
}
