//! Agent hook: blocks the first time an agent is about to ask the user, and
//! tells it to try the rein programs first. The next time passes.

use polyhook::response::serialize_response;
use polyhook::types::HookResponse;
use rein_first::Error;

const USAGE: &str = "\
Agent hook: asks the agent once if it really needs the user.

Usage: rein-first    (reads the hook event as JSON on stdin)

Set it as a PreToolUse hook with the matcher \"WrapUp|AskUserQuestion\",
and as a Stop hook.";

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
        // One process is one hook run, so the time and the process id name the run.
        let seconds = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
        eprintln!(
            "rein-first: {e}. This is our fault, not yours. The check is skipped and does not \
             block the agent. Run code: {seconds}-{}",
            std::process::id()
        );
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let event = polyhook::read().map_err(Error::Input)?;
    if let Some(block) = rein_first::check(&event)? {
        return polyhook::respond(&block).map_err(Error::Output);
    }
    // Not `respond(approve)`: on Claude Code that is an explicit "allow", which
    // can skip the question to the user. Without the event, polyhook stays neutral.
    println!(
        "{}",
        serialize_response(&HookResponse::approve(), &event.caller)
    );
    Ok(())
}
