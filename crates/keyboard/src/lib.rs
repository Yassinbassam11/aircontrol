//! The on-screen keyboard: layouts, swipe decoding and text state.
//! Knows nothing about windows or drawing.
mod board;
pub mod decode;
pub mod layout;

pub use board::{Keyboard, Snapshot, Stroke, TextAction};
pub use decode::Lexicon;
pub use layout::{Action, Key, Lang, Layer, Layout};
