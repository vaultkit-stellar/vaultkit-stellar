# Withdrawal queue for illiquid strategies

**Complexity:** High

## Context

When a strategy cannot return funds immediately, `max_withdraw` drops and large withdrawals fail. Users need a way to queue a request.

## Current behaviour

`withdraw` and `redeem` revert with `ExceededMaxWithdraw` / `ExceededMaxRedeem` when liquidity is short (see the illiquid tests in `contracts/vault/tests/strategies.rs`).

## What done looks like

- `request_redeem(shares, owner)` locks shares and records a request; `claim(request_id)` pays out once liquidity allows, at a price fixed by a clear rule (documented).
- Requests are processed in order; a request can be cancelled before it is filled.
- The withdraw panel offers to queue when the amount exceeds `max_withdraw`, and the portfolio shows pending requests.

## Files

- `contracts/vault/src/contract.rs`
- `contracts/vault/src/storage.rs`
- `packages/sdk/src/vault.ts`
- `apps/web/components/DepositWithdraw.tsx`
- `apps/web/components/Portfolio.tsx`

## How to test

Use `contracts/strategy-lossy` with `set_liquidity_limit` to simulate illiquidity; test ordering, cancellation and price rules.
