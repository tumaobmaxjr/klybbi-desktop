//! The sound design code for the website. How to use it is in `profile-spec/DESIGN.md`.
//!
//! Build it with
//! `cargo build --release -p klybbi-design --target wasm32-unknown-unknown`

use klybbi_core::{DESIGN_VERSION, Design};
use std::cell::RefCell;

thread_local! {
    static PACK: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The newest design version that `make` knows.
// SAFETY: nothing else in this file is called `version`.
#[unsafe(no_mangle)]
pub extern "C" fn version() -> u32 {
    DESIGN_VERSION
}

/// Makes a sound pack and returns its size in bytes. Returns 0 for an unknown version or
/// a value over 100.
// SAFETY: nothing else in this file is called `make`.
#[unsafe(no_mangle)]
pub extern "C" fn make(
    version: u32,
    depth: u32,
    click: u32,
    body: u32,
    spring: u32,
    length: u32,
    softness: u32,
) -> usize {
    let design = Design::new(version, [depth, click, body, spring, length, softness]);
    let pack = design.map(|design| design.to_zip("My sound", "Designed in Klybbi"));
    PACK.with_borrow_mut(|last| {
        *last = pack.unwrap_or_default();
        last.len()
    })
}

/// Where the last pack is in memory. It stays there until the next `make`.
// SAFETY: nothing else in this file is called `result`.
#[unsafe(no_mangle)]
pub extern "C" fn result() -> *const u8 {
    PACK.with_borrow(|pack| pack.as_ptr())
}
