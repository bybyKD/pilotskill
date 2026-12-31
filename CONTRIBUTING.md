# Contributing

Bug reports, routing examples and focused fixes are welcome. Share a minimal synthetic example and remove private paths, prompts and credentials.

## Getting started

Install stable Rust with Cargo, then run

```sh
cargo fmt --check
cargo test --all-targets --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked -- demo
```

For routing changes, add positive and negative cases and run the offline benchmark. Explain any changed recommendations. Live Codex tests require explicit owner approval and can consume usage.

Open an issue for substantial changes before implementing them. Keep installation changes preview-first and preserve unrelated Codex settings. Report security concerns privately through GitHub's security reporting feature when available. Avoid posting secrets in issues.
