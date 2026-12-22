# Blend lending strategy adapter

**Complexity:** High

## Context

The only shipped strategy is a sponsor-funded stream. Real yield on Stellar comes from lending markets such as Blend.

## Current behaviour

`crates/strategy-interface` defines the interface; `contracts/strategy-stream` is the only implementation.

## What done looks like

- New `contracts/strategy-blend` implementing `StrategyInterface` by supplying the vault's asset to a Blend pool and redeeming on `withdraw`.
- `total_value` reflects supplied balance plus accrued interest, rounded against the vault; `max_withdraw` reflects pool liquidity.
- Tests run against Blend's contracts in the Soroban test environment (pull them in as wasm fixtures), including a pool with low liquidity.
- Deployed on testnet by an option in `scripts/deploy-testnet.sh`; documented with its risks.

## Files

- `contracts/strategy-blend` (new)
- `crates/strategy-interface/src/lib.rs`
- `scripts/deploy-testnet.sh`
- `apps/web/components/StrategyPanel.tsx`

## How to test

`cargo test -p vaultkit-strategy-blend`; then deposit, invest and withdraw against the testnet pool and record the transactions in `deployments/testnet.json`.
