//! Agent hook: blocks the first call of a tool that needs the user, and tells
//! the agent to try the rein programs first. The next call passes.

mod blocker;

use std::path::PathBuf;

use polyhook::response::serialize_response;
use polyhook::types::{HookEvent, HookEventEvent, HookResponse};

const USAGE: &str = "\
Agent hook: asks the agent once if it really needs the user.

Usage: rein-first    (reads the hook event as JSON on stdin)

Set it as a PreToolUse hook with the matcher \"WrapUp|AskUserQuestion\".";

/// Tools that hand the work back to the user.
const USER_TOOLS: [&str; 2] = ["WrapUp", "AskUserQuestion"];

const MESSAGE: &str = "\
Do you really need the user, or can you manage with our rein programs?
Work with rein as much as possible:
1. Run `rein list` and use the program that fits.
2. If no program fits, or a program has a gap, use a program to fix the gap, such as `gap-handler`.
3. Only if you cannot fix the gap, let the user know: call this tool again and it will pass.";

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--version" | "-V") => {
            println!("rein-first {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h") => {
            println!("{USAGE}");
            return;
        }
        Some(_) => {
            eprintln!("{USAGE}");
            std::process::exit(1);
        }
    }
    // Exit 1 is a non-blocking error: a broken hook must never lock the agent out.
    if let Err(e) = run() {
        eprintln!("rein-first: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let event = polyhook::read().map_err(|e| e.to_string())?;
    if needs_user(&event) && blocker::is_first_call(&state_dir()?, &blocker_key(&event))? {
        return polyhook::respond(&HookResponse::block(MESSAGE)).map_err(|e| e.to_string());
    }
    // Not `respond(approve)`: on Claude Code that is an explicit "allow", which
    // can skip the question to the user. Without the event, polyhook stays neutral.
    println!(
        "{}",
        serialize_response(&HookResponse::approve(), &event.caller)
    );
    Ok(())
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
