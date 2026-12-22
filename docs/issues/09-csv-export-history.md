# CSV export of depositor history

**Complexity:** Medium

## Context

Depositors want their deposits and withdrawals in a spreadsheet.

## Current behaviour

`fetchEvents` (`packages/sdk/src/events.ts`) returns decoded events with coverage; the activity list shows them on the vault page.

## What done looks like

- A button on the portfolio and vault pages downloads a CSV of the connected account's deposit and withdraw events: time, ledger, type, assets, shares, transaction hash.
- The file header states the ledger range covered, since the RPC keeps about a week of events.
- Amounts are written as exact decimal strings, never floats.

## Files

- `apps/web/components/Portfolio.tsx`
- `apps/web/components/Activity.tsx`
- `packages/sdk/src/events.ts`

## How to test

Unit test the CSV builder with bigint edge cases (i128 max, 1 stroop).
