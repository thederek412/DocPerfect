# Project Guidelines

## Versioning

- Increment `version` in `app/Cargo.toml` with every update to DocPerfect (for example, patch bumps for fixes and small improvements, minor bumps for feature sets).
- Run `cargo test` or `cargo build --release` in `app/` so `app/Cargo.lock` stays in sync; the Splash screen and About dialog read `env!("CARGO_PKG_VERSION")` automatically.
