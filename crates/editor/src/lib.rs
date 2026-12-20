//! Editing primitives use character offsets internally. File and protocol
//! adapters convert at the boundary, never slicing through a UTF-8 sequence.
mod alignment;
pub use alignment::Alignment;
mod changes;
mod document;
pub mod explorer;
mod project;
pub use changes::*;
pub use document::*;
pub use project::*;
