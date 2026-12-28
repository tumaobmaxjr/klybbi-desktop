//! One clock for keys and audio, in nanoseconds.
//!
//! Windows audio reports its playback times on the same counter, so a key press
//! and the moment it is heard can be compared directly.

use std::sync::OnceLock;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub fn now() -> u64 {
    static FREQUENCY: OnceLock<u64> = OnceLock::new();
    let frequency = *FREQUENCY.get_or_init(|| {
        let mut value = 0;
        // SAFETY: `value` is a valid place to write to. This can't fail on any supported Windows.
        let _ = unsafe { QueryPerformanceFrequency(&raw mut value) };
        u64::try_from(value).unwrap_or(0).max(1)
    });
    let mut ticks = 0;
    // SAFETY: `ticks` is a valid place to write to. This can't fail on any supported Windows.
    let _ = unsafe { QueryPerformanceCounter(&raw mut ticks) };
    let ticks = u128::from(u64::try_from(ticks).unwrap_or(0));
    u64::try_from(ticks * 1_000_000_000 / u128::from(frequency)).unwrap_or(u64::MAX)
}
