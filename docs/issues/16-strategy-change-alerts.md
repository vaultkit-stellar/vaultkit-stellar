# Alerts when a strategy change is proposed

**Complexity:** Medium

## Context

The notice period only protects depositors who notice the proposal.

## Current behaviour

`strategy_proposed` events are decoded by the SDK and shown on the vault page while pending.

## What done looks like

- A documented way to get notified: for example a scheduled GitHub workflow or small script using the SDK that watches given vaults and opens an issue or posts to a webhook.
- It handles the RPC's event retention by polling more often than the retention window and remembering the last ledger seen.

## Files

- `scripts/watch-proposals.ts` (new)
- `packages/sdk/src/events.ts`
- `docs`

## How to test

Propose a strategy on a testnet vault you own and confirm the alert fires once.
