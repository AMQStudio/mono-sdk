# Mono-SDK

Shared Waist-2 (`monoharness.body.v1`, protocol `1.0`) Rust SDK for MonoHarness bodies, extracted from MonoHarness@`292c7435`.

| Path | Crate | Version |
|---|---|---|
| `protocol/` | `monoharness-protocol` | `0.1.0` |
| `sdk/rust/` | `monoharness-body-sdk` | `0.1.0` |
| `body-kit/` | `monoharness-body-kit` | `0.1.0` |

Protocol and conformance **authority remain in MonoHarness** (`crates/protocol`, `crates/conformance`). This repository is the versioned distribution staging copy consumed by `mono-telegram` and `mono-whatsapp` via sibling-relative paths (`../mono-sdk/...`) carrying `version = "0.1.0"` requirements, so crates.io publication later only removes the `path` component.

## Build / test

```sh
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

## Publish gate

Not yet published to crates.io. Publish order when approved: `monoharness-protocol` → `monoharness-body-sdk` → `monoharness-body-kit`. Until then, consumers must clone `Mono-SDK` side by side with the plugin repository. See `EXTRACTION.md`.

License: Apache-2.0.
