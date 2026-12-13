# Contributing

Use synthetic data for provider and device tests. The default test suite opens no live provider session and targets no physical hardware.

- Run the root Rust tests and Clippy first.
- Build the desktop from its npm lockfile and run desktop Rust checks.
- Use the pinned firmware overlay and run the host checks before requesting a hardware test.
- Record pass, fail and unavailable evidence in `docs/verification.md`.
- Keep local Wi-Fi details, backups, pairing keys, provider responses and private photos out of the repository.

