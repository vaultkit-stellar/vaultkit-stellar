# Depositor allowlist extension

**Complexity:** High

## Context

Some vaults must restrict who can deposit (for example, a pilot with known testers).

## Current behaviour

`max_deposit` ignores the receiver; anyone may deposit.

## What done looks like

- An optional allowlist mode set at construction; admin can add and remove addresses (events for each).
- `max_deposit` and `max_mint` return 0 for receivers not on the list, as SEP-56 requires; withdrawals are never restricted.
- The conformance kit still passes with the allowlist on (allowlisted users).
- The creation wizard offers the option with its trade-offs.

## Files

- `contracts/vault/src/*`
- `contracts/factory/src/lib.rs`
- `apps/web/components/CreateWizard.tsx`
- `crates/vault-conformance`

## How to test

Vault tests for allowed, removed and never-allowed receivers, and transfers of shares to non-allowlisted accounts (decide and document the rule).
