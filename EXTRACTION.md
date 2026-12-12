# Extraction

- Source: MonoHarness@`292c7435` (full: `292c7435` chore: default valve chain_brake to opt-in and add SECURITY.md)
- Source paths → this repo:
  - `crates/protocol/` → `protocol/` (`monoharness-protocol`)
  - `sdk/rust/` → `sdk/rust/` (`monoharness-body-sdk`)
  - `plugins/kit/` → `body-kit/` (`monoharness-body-kit`)
- History attribution: `EXTRACTION-HISTORY.txt` (`git log --follow` per source path; `git-filter-repo` unavailable at extraction time, no history rewrite performed in the source repo).
- Changes vs source: manifest path rewiring only —
  - `sdk/rust/Cargo.toml`: dropped standalone `[workspace]`, protocol path `../../crates/protocol` → `../../protocol` (+ `version = "0.1.0"`), added `[lints] workspace = true`.
  - `body-kit/Cargo.toml`: SDK/protocol paths → `../sdk/rust`, `../protocol` (+ versions).
  - Root `Cargo.toml`: new workspace (`protocol`, `sdk/rust`, `body-kit`) with `workspace.package` 0.1.0/2024/Apache-2.0 and workspace lints/deps.
  - `protocol/Cargo.toml`: unchanged (workspace inheritance now satisfied by this root).
- No source (`.rs`) changes. Waist-2 wire: `monoharness.body.v1`, protocol `1.0`; compatibility `(M_msg == M_gw) && (m_msg <= m_gw)`.
- Gates:
  1. crates.io publication (owner action, secrets) — until then sibling-path consumption only.
  2. Conformance authority (`monoharness-conformance`) stays in MonoHarness; this repo does not relocate it.
- OpenSpec: MonoHarness change `extract-telegram-whatsapp-pilots`.
