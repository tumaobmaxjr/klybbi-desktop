//! Sound mixing and key tracking for Klybbi.
//!
//! This crate must stay free of Windows code, so it can be tested on any system
//! and later run on the website.

mod key;
mod keys;
mod limiter;
mod mixer;
mod profile;
mod sound;
mod switch;
mod touch;

pub use key::Key;
pub use keys::HeldKeys;
pub use limiter::CEILING;
pub use mixer::{MAX_VOICES, Mixer};
pub use profile::{Category, FORMAT_VERSION, LARGEST_ZIP, Profile, ProfileError};
pub use sound::{SAMPLE_RATE, Sound, SoundError};
pub use switch::{Choice, Motion, Switch, Variation};
pub use touch::{Hit, Touch};
