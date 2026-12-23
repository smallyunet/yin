mod check;
mod diagnostic;
mod eval;
mod format;
mod lsp;
mod syntax;
mod value;

pub use check::{CheckSession, check_program};
pub use diagnostic::{Diagnostic, ErrorCode, SourceSpan, YinError};
pub use eval::{Engine, Host, ProgramResult, ReplSession};
pub use format::format_source;
pub use lsp::run_language_server;
pub use syntax::{Expr, Form, ParsedProgram, parse};
pub use value::{Type, Value};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(target_arch = "wasm32")]
mod wasm;
