//! Remembers which agents already got the message, as one empty file each.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use crate::error::Error;

/// After this time the next call is a first call again.
const RESET_AFTER: Duration = Duration::from_secs(30 * 60);

/// Returns true for the first call of `key` since the last reset.
pub fn is_first_call(dir: &Path, key: &str) -> Result<bool, Error> {
    let fail = |source| state_error(dir, source);
    fs::create_dir_all(dir).map_err(fail)?;
    remove_expired(dir)?;
    // `create_new` is atomic, so only one of two calls at once is the first.
    match fs::File::create_new(dir.join(file_name(key))) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(fail(e)),
    }
}

fn state_error(path: &Path, source: std::io::Error) -> Error {
    Error::State {
        path: path.to_path_buf(),
        source,
    }
}

fn remove_expired(dir: &Path) -> Result<(), Error> {
    let fail = |source| state_error(dir, source);
    for entry in fs::read_dir(dir).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        match remove_if_expired(&entry) {
            // Another call can remove the same file first.
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            result => result.map_err(|e| state_error(&entry.path(), e))?,
        }
    }
    Ok(())
}

fn remove_if_expired(entry: &fs::DirEntry) -> std::io::Result<()> {
    let time = entry.metadata()?.modified()?;
    // A time far in the future is stale too: the clock moved back. A small skew is not.
    let distance = time.elapsed().unwrap_or_else(|ahead| ahead.duration());
    if distance >= RESET_AFTER {
        fs::remove_file(entry.path())?;
    }
    Ok(())
}

/// The key comes from the hook input, so it must not leave the state folder.
fn file_name(key: &str) -> String {
    key.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}
