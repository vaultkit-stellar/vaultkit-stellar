# Integration guide for wallets

**Complexity:** Medium

## Context

Wallets could show vault shares as positions with their current value.

## Current behaviour

The SDK can read balances and previews; there is no written guide for wallet developers.

## What done looks like

- `docs/WALLET_INTEGRATION.md`: how to detect a SEP-56 vault (the checker's interface check), value shares with `preview_redeem`, show liquidity limits, and build deposit and withdraw transactions with slippage protection.
- Runnable code samples tested in CI.

## Files

- `docs/WALLET_INTEGRATION.md` (new)
- `packages/sdk/README.md`

## How to test

Samples compiled and run as part of `pnpm test` against recorded data.
