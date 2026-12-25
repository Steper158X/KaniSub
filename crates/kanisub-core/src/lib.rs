//! KaniSub's subtitle logic. No interface code and no dependency on one.

pub mod ass;
pub mod charset;
pub mod document;
pub mod edit;
pub mod format;
pub mod history;
pub mod links;
pub mod matroska;
pub mod original;
pub mod peaks;
pub mod plain;
pub mod post;
pub mod properties;
pub mod recovery;
pub mod scenes;
pub mod script;
pub mod search;
pub mod selection;
pub mod shift;
pub mod sight;
pub mod spelling;
pub mod srt;
pub mod style;
pub mod tags;
mod thai;
pub mod time;
pub mod timecodes;
pub mod timing;
pub mod widest;

pub use document::{ChangeSet, Document, Line, Span};
pub use format::Format;
pub use history::{Edit, History};
pub use selection::Selection;
pub use sight::Sight;
pub use style::{Colour, Style};
pub use timing::Timing;
