# Support assets with other decimal counts in UI

**Complexity:** Medium

## Context

The contracts read the asset's decimals, but the app has only been exercised with 7-decimal assets (XLM, USDC).

## Current behaviour

`parseAmount` and `formatAmount` take a decimals argument, and the vault page uses `asset_decimals` from `vault_info`; the share price helper and chart scaling assume reasonable decimal counts.

## What done looks like

- Create and use vaults for test tokens with 0, 2, 6 and 18 decimals on testnet.
- Inputs, previews, chart and portfolio show correct values; documentation lists the supported range.

## Files

- `apps/web/lib/format.ts`
- `apps/web/components/*`
- `packages/sdk/src/amounts.ts`

## How to test

Unit tests for formatting at each decimal count; a live test that deploys a SEP-41 test token with 18 decimals and deposits.
