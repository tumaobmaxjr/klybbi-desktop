//! Sound mixing and key tracking for Klybbi.
//!
//! This crate must stay free of Windows code, so it can be tested on any system
//! and later run on the website.

mod keys;
mod mixer;
mod sound;

pub use keys::HeldKeys;
pub use mixer::{CEILING, MAX_VOICES, Mixer};
pub use sound::{SAMPLE_RATE, Sound, SoundError};
