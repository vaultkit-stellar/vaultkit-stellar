# Resource cost report per function in CI

**Complexity:** Medium

## Context

Soroban charges for CPU, memory and ledger access. Regressions in contract cost should be visible in pull requests.

## Current behaviour

Tests check behaviour only.

## What done looks like

- A test or script that runs each vault function in the Soroban test environment with budget tracking and writes a table (CPU instructions, memory, read/write bytes).
- CI posts or uploads the table and fails if a function exceeds a stored limit by more than a set margin.

## Files

- `contracts/vault/tests` (new cost test)
- `.github/workflows/ci.yml`

## How to test

Run it locally, commit the baseline, then make a deliberate costly change and confirm CI flags it.
