//! Sound mixing and key tracking for Klybbi.
//!
//! This crate must stay free of Windows code, so it can be tested on any system
//! and later run on the website.

mod category;
mod design;
mod key;
mod keys;
mod limiter;
mod mixer;
#[cfg(feature = "packs")]
mod profile;
mod sound;
mod switch;
mod synth;
mod touch;
mod zip_writer;

pub use category::Category;
pub use design::{DESIGN_VERSION, Design, LARGEST_VALUE, STARTING_POINTS, SURPRISE};
pub use key::Key;
pub use keys::HeldKeys;
pub use limiter::CEILING;
pub use mixer::{MAX_VOICES, Mixer};
#[cfg(feature = "packs")]
pub use profile::{LARGEST_ZIP, Profile, ProfileError};
pub use sound::{SAMPLE_RATE, Sound, SoundError};
pub use switch::{Choice, Motion, Switch, Variation};
pub use touch::{Hit, Touch};

/// The newest sound pack format that this version can read.
pub const FORMAT_VERSION: i64 = 1;
