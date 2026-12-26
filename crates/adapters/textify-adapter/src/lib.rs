//! WebAssembly exports.
#[cfg(feature = "json")]
pub use textify_json as json;
#[cfg(feature = "lines")]
pub use textify_mermaid::Mermaid as Outline;
pub use textify_syntax;
#[cfg(feature = "lines")]
pub use textify_syntax::Document;
#[cfg(target_arch = "wasm32")]
mod web;
