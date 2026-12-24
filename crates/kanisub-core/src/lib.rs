//! KaniSub's subtitle logic. No interface code and no dependency on one.

pub mod ass;
pub mod charset;
pub mod document;
pub mod history;
pub mod peaks;
pub mod search;
pub mod selection;
pub mod spelling;
pub mod tags;
mod thai;
pub mod time;
pub mod timecodes;

pub use document::{Document, Line, Span};
pub use history::{Edit, History};
pub use selection::Selection;
