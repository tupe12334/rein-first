//! Remembers which agents already got the message, as one empty file each.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

/// After this time the next call is a first call again.
const RESET_AFTER: Duration = Duration::from_secs(30 * 60);

/// Returns true for the first call of `key` since the last reset.
pub fn is_first_call(dir: &Path, key: &str) -> Result<bool, String> {
    let fail = |e: std::io::Error| {
        format!(
            "check skipped, not blocked: cannot use the state folder {}. Set XDG_STATE_HOME to a writable folder. Cause: {e}",
            dir.display()
        )
    };
    fs::create_dir_all(dir).map_err(fail)?;
    remove_expired(dir).map_err(fail)?;
    // `create_new` is atomic, so only one of two calls at once is the first.
    match fs::File::create_new(dir.join(file_name(key))) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(fail(e)),
    }
}

fn remove_expired(dir: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)?.flatten() {
        let expired = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| time.elapsed().is_ok_and(|age| age >= RESET_AFTER));
        if expired {
            // Another call can remove the same file first.
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// The key comes from the hook input, so it must not leave the state folder.
fn file_name(key: &str) -> String {
    key.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}
