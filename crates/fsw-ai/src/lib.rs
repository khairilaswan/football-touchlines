//! Football Universe AI gateway.
//!
//! One interface for text models, local or online: the game asks for a
//! completion and this crate routes it to the configured provider, with a
//! cache, a token budget and a timeout. Any failure returns an error and the
//! game falls back to its template text, so it always stays playable.

pub mod catalogue;
pub mod config;
pub mod fit;
pub mod gateway;
pub mod hardware;
pub mod images;
pub mod keys;
pub mod local;
pub mod resources;
pub mod voice;

pub use catalogue::Catalogue;
pub use config::{Advanced, AiConfig, Intensity, Mode};
pub use gateway::{AiError, Completion, Gateway, Meter, Request};
