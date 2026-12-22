# Multi-strategy allocation with weights

**Complexity:** High

## Context

One strategy per vault concentrates risk. Many vaults spread assets across several strategies.

## Current behaviour

The vault stores a single `Option<Address>` strategy (`contracts/vault/src/storage.rs`). `total_assets` adds one `total_value` call.

## What done looks like

- The vault holds a bounded list of strategies (e.g. up to 5) with target weights in bps.
- Adding or removing a strategy goes through the notice period; `invest` and `divest` take a strategy index; withdrawals pull from strategies in a defined order.
- `total_assets`, `max_withdraw` and the snapshot logic cover all strategies; `vault_info` returns the list.
- The vault page shows each strategy's share; the checker's strategy check covers each one.

## Files

- `contracts/vault/src/*`
- `packages/sdk/src/vault.ts`
- `packages/sdk/src/checker.ts`
- `apps/web/app/vaults/[id]/page.tsx`

## How to test

Extend `contracts/vault/tests/strategies.rs` with two lossy strategies at once (one illiquid, one losing); keep the OpenZeppelin comparison tests green.
