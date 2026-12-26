//! WebAssembly exports and native compatibility utilities.
pub use textify_syntax;
#[cfg(all(feature = "lines", any(test, target_arch = "wasm32")))]
mod kinds;
#[cfg(feature = "json")]
pub use textify_json as json;
#[cfg(feature = "lines")]
pub use textify_mermaid::Mermaid as Outline;
#[cfg(feature = "lines")]
pub use textify_syntax::Document;
#[cfg(target_arch = "wasm32")]
mod web;
