use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::TempDir;

/// Builds a PreToolUse event. Inputs here never contain quotes, so `format!` is safe.
fn event(tool: &str, session: &str, agent: Option<&str>) -> String {
    let agent = agent
        .map(|a| format!(r#","agent_id":"{a}""#))
        .unwrap_or_default();
    format!(
        r#"{{"hook_event_name":"PreToolUse","tool_name":"{tool}","tool_input":{{}},"session_id":"{session}"{agent}}}"#
    )
}

/// Runs the hook once and returns its stdout.
fn run(state: &Path, input: &str) -> String {
    let out = Command::cargo_bin("rein-first")
        .unwrap()
        .env("XDG_STATE_HOME", state)
        .env("POLYHOOK_CALLER", "claude-code")
        .write_stdin(input.to_string())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(out).unwrap()
}

/// True when the hook blocked the call. A pass must be exactly `{}`, never "allow".
fn is_blocked(stdout: &str) -> bool {
    if stdout.contains(r#""permissionDecision":"deny""#) {
        assert!(
            stdout.contains("rein programs"),
            "block message missing: {stdout}"
        );
        return true;
    }
    assert_eq!(stdout.trim(), "{}", "pass must be neutral: {stdout}");
    false
}

fn marker_dir(state: &Path) -> std::path::PathBuf {
    state.join("rein-first")
}

fn markers(state: &Path) -> Vec<std::path::PathBuf> {
    fs::read_dir(marker_dir(state))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect()
}

#[test]
fn blocks_the_first_call_then_passes() {
    for tool in ["WrapUp", "AskUserQuestion"] {
        let state = TempDir::new().unwrap();
        let input = event(tool, "s1", None);
        assert!(is_blocked(&run(state.path(), &input)), "{tool} first call");
        assert!(
            !is_blocked(&run(state.path(), &input)),
            "{tool} second call"
        );
        assert!(!is_blocked(&run(state.path(), &input)), "{tool} third call");
    }
}

#[test]
fn blocks_again_after_the_reset() {
    let state = TempDir::new().unwrap();
    let input = event("WrapUp", "s1", None);
    assert!(is_blocked(&run(state.path(), &input)));

    let set_age = |minutes: u64| {
        let when = SystemTime::now() - Duration::from_secs(minutes * 60);
        for path in markers(state.path()) {
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(when)
                .unwrap();
        }
    };

    set_age(29);
    assert!(
        !is_blocked(&run(state.path(), &input)),
        "29 minutes is still blocked"
    );

    set_age(31);
    assert!(
        is_blocked(&run(state.path(), &input)),
        "31 minutes must reset"
    );
    assert!(!is_blocked(&run(state.path(), &input)));
}

#[test]
fn each_session_and_subagent_has_its_own_blocker() {
    let state = TempDir::new().unwrap();
    assert!(is_blocked(&run(
        state.path(),
        &event("WrapUp", "s1", Some("a1"))
    )));
    assert!(is_blocked(&run(state.path(), &event("WrapUp", "s1", None))));
    assert!(is_blocked(&run(
        state.path(),
        &event("WrapUp", "../../s2", None)
    )));

    // Only the rein-first folder exists, and it holds one file per blocker.
    let entries: Vec<_> = fs::read_dir(state.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0], "rein-first");
    assert_eq!(markers(state.path()).len(), 3);
}

#[test]
fn ignores_other_tools() {
    let state = TempDir::new().unwrap();
    assert!(!is_blocked(&run(state.path(), &event("Bash", "s1", None))));
    assert!(is_blocked(&run(state.path(), &event("WrapUp", "s1", None))));
}

#[test]
fn fails_open() {
    let state = TempDir::new().unwrap();
    Command::cargo_bin("rein-first")
        .unwrap()
        .env("XDG_STATE_HOME", state.path())
        .write_stdin("no json")
        .assert()
        .code(1);

    // A state path that is a file cannot hold markers: the hook must exit 1 and pass.
    let file = state.path().join("not-a-dir");
    fs::write(&file, "").unwrap();
    Command::cargo_bin("rein-first")
        .unwrap()
        .env("XDG_STATE_HOME", &file)
        .env("POLYHOOK_CALLER", "claude-code")
        .write_stdin(event("WrapUp", "s1", None))
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("rein-first:"));
}
