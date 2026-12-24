# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Nothing has been released or published yet.

## Unreleased

### Added

- `vault-math`: share and asset conversions with a virtual decimals offset and 256-bit products, with property tests.
- Vault contract: SEP-56 with SEP-41 shares, own accounting of idle and invested assets, deposit cap, deposit pause, strategy changes with a notice period, invest, divest, permissionless sync, emergency exit, minimum idle share and on-chain share price snapshots.
- Strategy interface crate and the stream strategy (sponsor-funded rewards released over time).
- Test-only lossy strategy and OpenZeppelin reference vault for comparison and loss tests.
- Factory that deploys vaults and stream strategies and lists them.
- `scripts/deploy-testnet.sh`: one-command testnet deployment with a smoke test; addresses and hashes in `deployments/testnet.json`.
- `vault-conformance`: SEP-56 conformance kit for contract tests, proven against broken vaults.
- `@vaultkit-stellar/sdk` (workspace package, not on npm): vault, factory, stream and token clients, events with RPC coverage, read-only checks.
- `@vaultkit-stellar/cli` (workspace package, not on npm): `vaultkit-check`, a read-only checker for deployed vaults.
- Web app: vault list, vault page, creation wizard, deposit and withdraw with slippage protection, management controls, checker, portfolio and docs.
- CI for Rust, TypeScript and browser tests; a daily live-testnet workflow.
