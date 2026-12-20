//! Editing primitives use character offsets internally. File and protocol
//! adapters convert at the boundary, never slicing through a UTF-8 sequence.
mod changes;
mod document;
mod project;
pub use changes::*;
pub use document::*;
pub use project::*;
