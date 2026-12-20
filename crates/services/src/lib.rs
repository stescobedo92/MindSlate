//! Local subprocess adapters. The editor never downloads a server or
//! executes tasks from a project configuration file.
pub mod git;
pub mod lsp;
mod program;
pub mod terminal;
