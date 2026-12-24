//! KaniSub's subtitle logic. No interface code and no dependency on one.

pub mod ass;
pub mod document;
pub mod history;
pub mod peaks;
pub mod search;
pub mod selection;
pub mod stats;
pub mod time;

pub use document::{Document, Line, Span};
pub use history::{Edit, History};
pub use selection::Selection;
