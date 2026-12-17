//! WebAssembly exports and native compatibility utilities.
pub use textify_syntax;
#[cfg(feature = "lines")]
mod lines;
#[cfg(feature = "lines")]
pub use lines::{Document, Markdown, Outline, OutlineWire};
#[cfg(feature = "json")]
pub use textify_json as json;
#[cfg(feature = "measure")]
pub mod meter;
#[cfg(target_arch = "wasm32")]
mod web;
