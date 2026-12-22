# Performance fee with high-water mark

**Complexity:** High

## Context

Vault managers often take a share of profits. VaultKit has no fees today, so a manager has no on-chain way to be paid.

## Current behaviour

`sync` records gains and losses (`contracts/vault/src/contract.rs`, `Synced` event) but mints nothing. There is no fee recipient or fee rate in `VaultConfig`.

## What done looks like

- Admin can set a fee rate (bps, capped, e.g. 20%) and a recipient; changes use the same notice period as strategy changes.
- On `sync`, if the share price is above the stored high-water mark, the vault mints fee shares worth `fee × gain above the mark` to the recipient and raises the mark. No fee is charged on recovering earlier losses.
- Fee minting rounds in favour of depositors.
- New `fee_charged` event; `vault_info` exposes rate, recipient and mark; the vault page shows them under admin powers.

## Files

- `contracts/vault/src/contract.rs`
- `contracts/vault/src/storage.rs`
- `contracts/vault/src/events.rs`
- `crates/vault-math/src/lib.rs`
- `packages/sdk/src/vault.ts`
- `apps/web/components/ManagePanel.tsx`

## How to test

Add tests in `contracts/vault/tests/strategies.rs`: gain then fee, loss then recovery (no fee until above the mark), fee rate change waiting for the delay, rounding. Run `cargo test -p vaultkit-vault`.
