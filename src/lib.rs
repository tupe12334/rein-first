//! Asks an agent once if it really needs the user, or if a rein program can do it.
//!
//! Call [`check`] from your own polyhook hook. The `rein-first` binary is a
//! ready hook that does only this.

mod blocker;

use std::path::PathBuf;

use polyhook::types::{HookEvent, HookEventEvent, HookResponse};

/// Tools that hand the work back to the user.
const USER_TOOLS: [&str; 2] = ["WrapUp", "AskUserQuestion"];

const MESSAGE: &str = "\
Do you really need the user, or can you manage with our rein programs?
Work with rein as much as possible:
1. Run `rein list` and use the program that fits.
2. If no program fits, or a program has a gap, use a program to fix the gap, such as `gap-handler`.
3. Only if you cannot fix the gap, let the user know: call this tool again and it will pass.";

/// Returns the block for the first `WrapUp` or `AskUserQuestion` call of an
/// agent. Returns `None` when this hook has nothing to say about the event.
///
/// # Errors
///
/// When the state folder cannot be used. Let the call pass then, or the agent
/// can never reach the user.
pub fn check(event: &HookEvent) -> Result<Option<HookResponse>, String> {
    if needs_user(event) && blocker::is_first_call(&state_dir()?, &blocker_key(event))? {
        return Ok(Some(HookResponse::block(MESSAGE)));
    }
    Ok(None)
}

fn needs_user(event: &HookEvent) -> bool {
    event.event == HookEventEvent::ToolBefore
        && event
            .tool
            .as_deref()
            .is_some_and(|tool| USER_TOOLS.contains(&tool))
}

/// A subagent shares the session id, so its call must not open the way for the
/// main agent.
fn blocker_key(event: &HookEvent) -> String {
    let agent = event.agent_id.as_deref().unwrap_or("main");
    format!("{}.{agent}", event.session_id)
}

fn state_dir() -> Result<PathBuf, String> {
    // The XDG spec says to ignore a relative path.
    let xdg = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let state = match xdg {
        Some(path) => path,
        None => std::env::home_dir()
            .ok_or("no home directory")?
            .join(".local/state"),
    };
    Ok(state.join("rein-first"))
}
