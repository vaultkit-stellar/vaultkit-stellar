# Fuzz target for vault maths

**Complexity:** Medium

## Context

Property tests cover `vault-math` with proptest. A coverage-guided fuzzer finds different edge cases.

## Current behaviour

`crates/vault-math/tests/properties.rs` runs 5,000 cases per property.

## What done looks like

- A `cargo fuzz` target in `crates/vault-math/fuzz` checking: no panics on any input, previews round in the vault's favour, round trips never gain value, results match a reference implementation using `num-bigint`.
- A short fuzz run in the scheduled workflow.

## Files

- `crates/vault-math/fuzz` (new)
- `.github/workflows/live-testnet.yml or a new scheduled workflow`

## How to test

`cargo +nightly fuzz run vault_math -- -max_total_time=60`.
