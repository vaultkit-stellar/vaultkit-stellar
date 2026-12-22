# Conformance check for minimum idle percentage

**Complexity:** Medium

## Context

VaultKit vaults promise to keep `min_idle_bps` idle. The conformance kit checks SEP-56 behaviour but not this promise.

## Current behaviour

`crates/vault-conformance/src/lib.rs` defines the `Check` enum (Interface, Rounding, Previews, ZeroAndMax, Authorization, Events, DonationAttack).

## What done looks like

- A new opt-in check, enabled with a config flag, that invests as far as allowed and asserts idle never falls below the configured share.
- A broken vault in `tests/broken.rs` that ignores the minimum is caught.

## Files

- `crates/vault-conformance/src/checks.rs`
- `crates/vault-conformance/src/lib.rs`
- `crates/vault-conformance/tests/broken.rs`

## How to test

`cargo test -p vault-conformance`.
