//! Platform-independent logic: hand features, filtering, gestures, pointer, snapping.
//! Nothing in this crate touches the OS, so every behaviour can be tested by replay.
pub mod config;
pub mod engine;
pub mod filter;
pub mod gesture;
pub mod hand;
pub mod pointer;
pub mod snap;
pub mod synth;

pub use config::Config;
pub use engine::{Engine, Event, Mode, Output};
pub use hand::{HandFrame, P2, P3};
pub use snap::Rect;
