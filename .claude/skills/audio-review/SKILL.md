---
name: audio-review
description: Review klybbi-desktop audio code for anything unsafe in the audio callback, such as allocation, locks, file access, logging or panics. Use after any change to engine/src/audio.rs or to core code the callback runs.
---

# Audio review

Follow every function the audio callback calls, including those in `core/`. The callback has a few milliseconds. If it is late, people hear a crackle.

**Not allowed in the callback:**

- Memory: `Vec`, `Box`, `String`, `format!`, `clone` of owned data, `collect`, or dropping any of these
- Waiting: `Mutex`, `RwLock`, blocking channels, `sleep`, `join`
- Slow or unpredictable work: files, `println!`, logging, Windows calls other than reading the clock
- Panics: indexing that can go out of range, `unwrap`, `expect`, integer overflow, division by zero

**Must be true:**

- The callback body runs inside `assert_no_alloc`, so debug builds stop on any allocation.
- Sounds are fully loaded before the stream starts. New sounds are swapped in, and the old ones are freed on another thread.
- Every loop has a fixed upper limit.
- The number of voices never goes over 32, and the output never goes over the ceiling.
- A full or empty queue is handled without waiting.
- Late key messages are dropped, not played.
- Messages to the callback say which sound to play, never which key was pressed. Measurements say neither.
- The limiter adds no delay, so it never looks ahead.

Report each problem with `file:line`, what goes wrong and the fix. If nothing is wrong, say so. Then run the `check` skill.
