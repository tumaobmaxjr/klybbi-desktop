//! Sound mixing and key tracking for Klybbi.
//!
//! This crate must stay free of Windows code, so it can be tested on any system
//! and later run on the website.

mod keys;
mod limiter;
mod mixer;
mod sound;
mod switch;
mod touch;

pub use keys::HeldKeys;
pub use limiter::CEILING;
pub use mixer::{MAX_VOICES, Mixer};
pub use sound::{SAMPLE_RATE, Sound, SoundError};
pub use switch::{KeyKind, Motion, Switch};
pub use touch::{Hit, Touch};
