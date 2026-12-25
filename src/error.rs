//! Every failure of the check, and what the reader of stderr must know.

use std::path::PathBuf;

/// Why the check did not run, so the call passes.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("check skipped, not blocked: cannot read the hook event on stdin. Check the hook registration. Cause: {0}")]
    Input(String),
    #[error("check skipped, not blocked: cannot write the reply to stdout. Check the hook runner. Cause: {0}")]
    Output(String),
    #[error("check skipped, not blocked: no home directory. Set XDG_STATE_HOME to an absolute, writable folder")]
    NoHome,
    #[error(
        "check skipped, not blocked: cannot use the state folder {path}. Set XDG_STATE_HOME to a writable folder. Cause: {source}",
        path = .path.display()
    )]
    State {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn each_text_names_the_skipped_check_and_a_remedy() {
        assert_eq!(
            Error::Input("eof".into()).to_string(),
            "check skipped, not blocked: cannot read the hook event on stdin. Check the hook registration. Cause: eof"
        );
        assert_eq!(
            Error::Output("closed".into()).to_string(),
            "check skipped, not blocked: cannot write the reply to stdout. Check the hook runner. Cause: closed"
        );
        assert_eq!(
            Error::NoHome.to_string(),
            "check skipped, not blocked: no home directory. Set XDG_STATE_HOME to an absolute, writable folder"
        );
        let state = Error::State {
            path: "/x/rein-first".into(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(
            state.to_string(),
            "check skipped, not blocked: cannot use the state folder /x/rein-first. Set XDG_STATE_HOME to a writable folder. Cause: denied"
        );
    }
}
