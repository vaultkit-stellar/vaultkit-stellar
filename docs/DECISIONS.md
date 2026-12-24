# Decisions

Choices made while building VaultKit, with the reason for each. Newest decisions are added at the end.

## Toolchain

1. **Rust 1.93.0, not 1.91.** Stellar CLI 30.1.0 needs rustc 1.93 or newer to install. The spec asks for 1.91+, so 1.93 satisfies both. Pinned in `rust-toolchain.toml` and CI.
2. **Contracts build only with `stellar contract build`.** soroban-sdk 28 refuses a plain `cargo build --target wasm32v1-none`. CI installs the CLI with the official `stellar/stellar-cli@v30.1.0` action.
3. **Release profile**: `opt-level = "z"`, LTO, `overflow-checks = true`, `panic = "abort"`. Overflow checks stay on in release because silent wrap-around in vault maths would be a loss of funds.

## Contracts

4. **Own accounting, library only for the share token.** The vault computes `total_assets` as idle balance plus strategy value. OpenZeppelin's `stellar-tokens` 0.8.0 provides the SEP-41 share token (`Base`, total supply, burnable). Its vault module assumes all assets sit in the vault, which does not hold once a strategy exists.
5. **Same maths and errors as OpenZeppelin where the behaviour is the same.** Error codes 403–412 match OpenZeppelin's vault, so tools written for it understand VaultKit. The comparison tests prove identical results with no strategy.
6. **`vault-math` as a separate `no_std` crate with 256-bit products.** It can be tested with proptest outside Soroban and reused by other vaults. Zero inputs return zero before any overflow check, as OpenZeppelin does.
7. **Strategy interface in its own crate** (`vaultkit-strategy-interface`), so third-party strategies depend on a few lines, not on the vault.
8. **Strategy changes need a notice period.** Default 24 hours. It can only grow (maximum 30 days) so the current value is a floor depositors can rely on.
9. **Immediate strategy change when the vault has no shares.** Nobody can be harmed, and it lets the factory attach a strategy in the creation transaction.
10. **Minimum idle share, default 10%.** Small withdrawals always work without touching the strategy. The admin can change it (0–100%).
11. **Withdrawals can never be paused.** Pausing and emergency exit block deposits and investing only.
12. **Short-paying strategies make withdrawals fail.** If a strategy returns less than requested, the vault reverts (`StrategyShortfall`) instead of paying the withdrawer from other depositors' idle funds.
13. **On-chain share price snapshots.** RPC keeps events for about a week, so long-term history cannot come from events. The vault keeps a 256-entry ring buffer written on `sync`, strategy changes and emergency exit; entries within an hour of the last one replace it so spam cannot flush history.
14. **`sync` is permissionless.** It changes no balances; it only records and snapshots.
15. **Stream strategy funded only by its sponsor.** Simple, honest yield for a testnet demo: the UI and README say the yield is a subsidy, not lending income. Unpaid rewards carry over when the sponsor tops up. Value is rounded against the vault.
16. **Factory is immutable.** It stores the wasm hashes at construction and has no admin. A new contract version means a new factory.
17. **Factory validates name (≤ 64 bytes) and symbol (≤ 16 bytes).** Keeps wallet displays sane.
18. **`vault_info` view.** One simulation returns everything the app and checker need, which keeps page loads to a few RPC calls.
19. **`contracts/oz-reference` and `contracts/strategy-lossy` are test-only.** They are in the workspace for tests and are never deployed by the script.

## Checker and conformance

20. **Two checkers.** The Rust conformance kit needs a contract in a test environment and can do anything (auth, donations, real deposits). The deployed-vault checker is read-only: it only simulates, so it is safe to point at any vault. Both state they are not an audit.
21. **Interface from the wasm itself.** The checker reads `contractspecv0` from the deployed code instead of trusting documentation.
22. **Fixed empty account.** The checker uses a public, fixed-seed address to check that an empty holder can withdraw nothing, so results are reproducible.
23. **Strategy value read twice before failing.** Two simulations can land on different ledgers while a stream accrues. A mismatch that survives a retry is a warning, an asset mismatch is a failure.

## TypeScript

24. **Workspace names under `@vaultkit-stellar`.** The name `vaultkit` is taken on npm, so the TypeScript packages use this scope as their workspace names.
25. **Amounts are `bigint` everywhere, parsing and formatting by string.** No floating point touches an amount. Charts convert to numbers only for drawing.
26. **Reads simulate with a random throwaway source account.** No funded account is needed to browse.
27. **Slippage protection by re-checking the preview.** Before signing, the app previews again and compares it with the quote the user saw, and also checks the simulated result of the prepared transaction. The tolerance defaults to 0.5%.

## Web app

28. **No server.** Every chain read happens in the browser via RPC. Nothing to operate, nothing to trust beyond the RPC.
29. **Addresses come from `deployments/testnet.json`.** The app imports the file the deploy script writes, so the app, docs and README cannot drift apart.
30. **Stellar Wallets Kit loaded only in the browser**, by dynamic import inside client components.
31. **Test wallet only in test builds.** When built with `NEXT_PUBLIC_VK_TEST_WALLET=1`, the app signs with a key Playwright injects into the page. Production builds never set the flag. The live test generates and funds a new key with Friendbot on each run, so no secret exists anywhere.
32. **Pull request CI does not touch testnet.** UI tests replay real RPC responses recorded from testnet, matched by method and contract call. The live flow runs in a separate daily workflow.
33. **Snapshot-only price chart.** Points are snapshots, `synced` events the RPC still has, and the live value. Nothing is interpolated.

## Process

34. **Testnet only, unaudited**, said in the README, the app banner and `deployments/testnet.json`.
35. **Publishing waits for approval.** The maintainers approved publishing on 2026-12-22, then deferred npm and crates.io (decisions 38 and 39).
36. **Releases run in GitHub Actions.** The registry token lives only in repository secrets and is never handled by people or tools outside the workflow; the release re-runs CI before publishing and skips versions already on the registry.
37. **Dependabot ignores `dtolnay/rust-toolchain` and `stellar/stellar-cli`.** Their tags are tool versions pinned on purpose, not action versions.
38. **The npm packages are not published.** The maintainers chose on 2026-12-24 to skip npm for now. The SDK and CLI are marked `private` and used from the repository; the release workflow publishes only the crates. Publishing later is tracked in issue #25.
39. **The crates are not published yet.** The maintainers chose on 2026-12-24 to defer crates.io as well. The Release workflow is ready; publishing is tracked in issue #26. Until then the crates are used as `git` dependencies.
