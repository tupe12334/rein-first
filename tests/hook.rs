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

fn stop(reply: &str) -> String {
    format!(
        r#"{{"hook_event_name":"Stop","session_id":"s1","stop_hook_active":true,"last_assistant_message":"{reply}"}}"#
    )
}

#[test]
fn blocks_one_stop_that_asks_in_plain_text() {
    let state = TempDir::new().unwrap();
    // The words of the stop that no hook caught.
    let input = stop(
        "**Decision for you:** may I commit, push and open the pull request for landing#178? The merge deploys.",
    );
    let out = run(state.path(), &input);
    assert!(out.contains(r#""decision":"block""#), "{out}");
    assert!(out.contains("rein list"), "{out}");
    assert!(out.contains("do not do it another way"), "{out}");
    assert_eq!(run(state.path(), &input).trim(), "{}");
}

#[test]
fn blocks_a_stop_that_asks_after_a_comma_or_with_do_you_want() {
    for reply in [
        "If it is fine, may I push?",
        "Do you want me to merge?",
        "Shall I?",
        "May I?",
    ] {
        let state = TempDir::new().unwrap();
        let out = run(state.path(), &stop(reply));
        assert!(out.contains(r#""decision":"block""#), "{reply}: {out}");
    }
}

#[test]
fn passes_a_stop_without_a_question_for_the_user() {
    let state = TempDir::new().unwrap();
    for reply in [
        "I pushed the branch.",
        "Why does the build fail? The lock file is old.",
        "I may impact the cache. Is that all?",
        "Why can I not reach the server?",
    ] {
        assert_eq!(run(state.path(), &stop(reply)).trim(), "{}", "{reply}");
    }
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

#[test]
fn reports_an_expired_marker_that_it_cannot_remove() {
    let state = TempDir::new().unwrap();
    // `remove_file` cannot remove a folder.
    let stuck = marker_dir(state.path()).join("stuck");
    fs::create_dir_all(&stuck).unwrap();
    let old = SystemTime::now() - Duration::from_secs(31 * 60);
    fs::File::open(&stuck).unwrap().set_modified(old).unwrap();
    Command::cargo_bin("rein-first")
        .unwrap()
        .env("XDG_STATE_HOME", state.path())
        .env("POLYHOOK_CALLER", "claude-code")
        .write_stdin(event("WrapUp", "s1", None))
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("rein-first/stuck. Make it"))
        .stderr(contains("Run code: "));
}

#[test]
fn a_marker_from_the_future_does_not_open_the_way() {
    let state = TempDir::new().unwrap();
    let input = event("WrapUp", "s1", None);
    assert!(is_blocked(&run(state.path(), &input)));
    let marker = marker_dir(state.path()).join(&markers(state.path())[0]);
    let set_ahead = |minutes: u64| {
        let time = SystemTime::now() + Duration::from_secs(minutes * 60);
        fs::File::open(&marker).unwrap().set_modified(time).unwrap();
    };
    // A small clock skew must not block the agent again and again.
    set_ahead(1);
    assert!(!is_blocked(&run(state.path(), &input)));
    set_ahead(24 * 60);
    assert!(is_blocked(&run(state.path(), &input)));
}

#[cfg(target_os = "linux")]
#[test]
fn reports_a_reply_that_did_not_reach_the_agent() {
    // The first call blocks and the `Bash` call passes: both replies are lost.
    for tool in ["WrapUp", "Bash"] {
        let state = TempDir::new().unwrap();
        let input = state.path().join("event.json");
        fs::write(&input, event(tool, "s1", None)).unwrap();
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_rein-first"))
            .env("XDG_STATE_HOME", state.path())
            .env("POLYHOOK_CALLER", "claude-code")
            .stdin(fs::File::open(&input).unwrap())
            .stdout(fs::File::create("/dev/full").unwrap())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{tool}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains("cannot write to stdout"),
            "{tool}: {stderr}"
        );
    }
}

#[test]
fn names_an_unknown_argument() {
    Command::cargo_bin("rein-first")
        .unwrap()
        .arg("--nope")
        .assert()
        .code(1)
        .stderr(contains("unknown argument \"--nope\""));
}
