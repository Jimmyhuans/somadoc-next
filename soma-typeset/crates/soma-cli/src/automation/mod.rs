//! Agent-facing automation over the same pipeline as `soma render`.
//!
//! * [`commands`]: the command registry (`doc.check`, `doc.render`, `doc.pages`,
//!   `doc.outline`, `text.extract`, `diagram.tikz`) and strict parameter
//!   validation. One table feeds `soma commands`, `engine.commands`, the MCP
//!   `command_list` tool and the `soma://commands` resource.
//! * [`headless`]: the synchronous session core shared by the CLI (`run`,
//!   `batch`, `serve`) and the MCP server.
//! * [`rpc`]: a JSON-lines control server (stdio or loopback TCP) with the
//!   `{"id","method","params"}` → `{"id","ok","result"|"error"}` envelope, used
//!   by `soma serve`.
//! * [`server`]: the MCP server (official `rmcp` SDK), used by `soma mcp`.
//! * [`workspace`]: capability-scoped filesystem policy for untrusted paths.
//! * [`budgets`]: ceilings on replies and inline render output.
//! * [`security`]: bounded line reads and the TCP auth-first handshake.
//!
//! The pipeline itself lives in the crate root (`build`, `render_bytes`,
//! `diagram_tikz`); nothing here re-implements typesetting.

pub mod budgets;
pub mod commands;
pub mod headless;
pub mod params;
pub mod rpc;
pub mod security;
pub mod server;
pub mod workspace;

pub use headless::Headless;
pub use server::SomaMcp;
pub use workspace::AuthorizedWorkspace;

use std::fmt;

/// A failed automation request. Every variant becomes an `error` string in a
/// JSON-lines reply or a tool error; nothing here panics.
#[derive(Debug)]
pub enum AutomationError {
    /// The request itself is wrong: unknown command, bad parameters, refused path.
    BadRequest(String),
    /// A filesystem or transport failure.
    Io(String),
    /// The document, template, engine or renderer failed.
    Other(String),
}

impl AutomationError {
    pub fn bad(message: impl Into<String>) -> Self {
        Self::BadRequest(message.into())
    }
}

impl fmt::Display for AutomationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadRequest(message) | Self::Io(message) | Self::Other(message) => {
                f.write_str(message)
            }
        }
    }
}

impl std::error::Error for AutomationError {}

/// Shorthand used throughout the automation modules.
pub type Result<T> = std::result::Result<T, AutomationError>;

/// Shorthand for a bad request.
pub(crate) fn bad(message: impl Into<String>) -> AutomationError {
    AutomationError::BadRequest(message.into())
}
