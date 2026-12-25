//! Every failure of the hook, and what the reader of stderr must know.

use std::path::PathBuf;

/// Why the check did not run or did not reach the agent.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("cannot read the hook event on stdin. Check the hook registration. Cause: {0}")]
    Input(String),
    #[error(
        "cannot write to stdout, so the reply did not reach the agent. Check the hook runner. Cause: {0}"
    )]
    Output(#[source] std::io::Error),
    #[error("unknown argument {0:?}. Run rein-first --help")]
    UnknownArgument(String),
    #[error("no home directory. Set XDG_STATE_HOME to an absolute, writable folder")]
    NoHome,
    #[error(
        "cannot use the state path {path}. Make it writable, delete it if it is broken, or set XDG_STATE_HOME to a writable folder. Cause: {source}",
        path = .path.display()
    )]
    State {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
