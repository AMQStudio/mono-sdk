# Mono-SDK

Shared Waist-2 (`monoharness.body.v1`, protocol `1.0`) Rust SDK for MonoHarness bodies.

| Path | Crate | Version |
|---|---|---|
| `protocol/` | `monoharness-protocol` | `0.1.0` |
| `sdk/rust/` | `monoharness-body-sdk` | `0.1.0` |
| `body-kit/` | `monoharness-body-kit` | `0.1.0` |

Protocol and conformance **authority remain in MonoHarness** (`crates/protocol`, `crates/conformance`); `protocol/` here is a copy, plus the plugin metadata types. This repository is the versioned distribution staging copy consumed by `mono-telegram` and `mono-whatsapp` via sibling-relative paths (`../mono-sdk/...`) carrying `version = "0.1.0"` requirements, so crates.io publication later only removes the `path` component.

## Several requests at once

By default a body gets the next action when it has answered the last one. A body that can work on several
actions at the same time declares it, and may then answer in any order:

- Rust: implement `ConcurrentBodyHandler` and call `run_stdio_concurrent`.
- Python and TypeScript: set `concurrent` to true on the handler.

The SDK then adds `_meta.concurrent = true` to the answer to `body/discover`, calls the handler from several
threads or tasks, and answers `action/cancel` while actions run.

## Hooks

A plugin that declares `contributes.events.hooks` is asked with `hook/decide` before an action is sent. Answer it
with `decide`: `allow`, or `deny` with a reason. A declared hook without an answer stops every action, because
nobody checked it.

## Tool arguments

Give `CapabilityDescriptor.parameters` the JSON Schema of the arguments; the model gets it as it is. Set
`flags.kind` (`read`, `network`, `write`, `exec`) so that reads can run together, and `flags.on_demand` for tools
that are rarely needed. Set `flags.undoable` when every change keeps what stood there before, stays in the
plugin's own storage or the chosen folder, and can be undone; the owner is not asked for such a change.

## Chat message payloads

The payload of a message percept is a JSON object. Besides the message text and attachments, a chat plugin may
include these fields:

| Field | Value | Meaning |
|---|---|---|
| `listen_only` | `true` | Nothing can be written in this chat (for example, read-only mode or an announcement group where this account is not an admin). |
| `history` | `true` | Kept for searching; nobody answers (for example, messages from before the app was connected, or a known group entry). |
| `chat_kind` | `"dm"`, `"group"`, or `"channel"` | Kind of conversation. |
| `chat_title` | string | Name of the group or channel. Leave it out when unknown. |
| `sender_phone` | string (`+<country><number>`) | Phone number of the sender when the platform knows it. Leave it out instead of guessing from an id. |
| `from_me` | `true` | The owner wrote the message in the app. |

## Build / test

```sh
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

## Publish gate

Not yet published to crates.io. Publish order when approved: `monoharness-protocol` → `monoharness-body-sdk` → `monoharness-body-kit`. Until then, consumers must clone `Mono-SDK` side by side with the plugin repository. See `EXTRACTION.md`.

License: Apache-2.0.
