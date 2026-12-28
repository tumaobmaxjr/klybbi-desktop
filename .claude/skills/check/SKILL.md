---
name: check
description: Run formatting, lint, tests and the license and security check for klybbi-desktop, then fix what fails. Use before every commit and pull request, or when asked to check the code.
---

# Check

Run all four from the repo root. The first two can run together with the last one.

```bash
cargo fmt --check
cargo deny check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

Then fix what failed:

- **fmt:** run `cargo fmt`.
- **clippy:** fix the code. Add `#[allow]` only with a comment that says why.
- **nextest:** find the cause first. Never delete, skip or loosen a test just to make it pass.
- **deny, license:** stop and ask before allowing a new license in `deny.toml`.
- **deny, banned crate:** the engine must have no internet code. Pick another crate.

Run all four again after a fix. Report the real result, including anything that still fails.

Tests can't judge sound. If the change affects audio, ask the user to type on it for a few minutes.
