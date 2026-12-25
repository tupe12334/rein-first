//! Agent hook: blocks the first time an agent is about to ask the user, and
//! tells it to try the rein programs first. The next time passes.

use std::io::Write;

use polyhook::response::serialize_response;
use polyhook::types::HookResponse;
use rein_first::Error;

const USAGE: &str = "\
Agent hook: asks the agent once if it really needs the user.

Usage: rein-first    (reads the hook event as JSON on stdin)

Set it as a PreToolUse hook with the matcher \"WrapUp|AskUserQuestion\",
and as a Stop hook.";

fn main() {
    // Exit 1 is a non-blocking error: a broken hook must never lock the agent out.
    if let Err(e) = run() {
        // One process is one hook run, so the time and the process id name the run.
        let seconds = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
        eprintln!(
            "rein-first: {e}. The check is skipped and does not block the agent. \
             To report this, open {}/issues and give this full message. Run code: {seconds}-{}",
            env!("CARGO_PKG_REPOSITORY"),
            std::process::id()
        );
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    // Not `args`: that panics on an argument that is not Unicode.
    let argument = std::env::args_os().nth(1);
    match argument.as_ref().map(|a| a.to_string_lossy()).as_deref() {
        None => {}
        Some("--version" | "-V") => {
            return print(concat!("rein-first ", env!("CARGO_PKG_VERSION"), "\n").as_bytes());
        }
        Some("--help" | "-h") => return print(format!("{USAGE}\n").as_bytes()),
        Some(unknown) => return Err(Error::UnknownArgument(unknown.to_string())),
    }
    let event = polyhook::read().map_err(Error::Input)?;
    if let Some(block) = rein_first::check(&event)? {
        let mut reply = Vec::new();
        polyhook::respond_to(&mut reply, &block)
            .map_err(|e| Error::Output(std::io::Error::other(e)))?;
        return print(&reply);
    }
    // Not `respond(approve)`: on Claude Code that is an explicit "allow", which
    // can skip the question to the user. Without the event, polyhook stays neutral.
    let pass = serialize_response(&HookResponse::approve(), &event.caller);
    print(format!("{pass}\n").as_bytes())
}

/// Not `println!`: that panics on a full or closed stdout. The flush is here
/// because a lost reply is seen only then.
fn print(text: &[u8]) -> Result<(), Error> {
    let mut stdout = std::io::stdout();
    stdout
        .write_all(text)
        .and_then(|()| stdout.flush())
        .map_err(Error::Output)
}
