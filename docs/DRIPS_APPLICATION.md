# Drips application draft

Submit the repository on its own. Text for the form fields is below.

## Project

VaultKit: safe tokenized vaults for Stellar. SEP-56 vault contracts with pluggable strategies, a factory, a conformance kit that vault authors run in `cargo test`, a read-only checker for deployed vaults (CLI and web), a TypeScript SDK and a web app. Testnet only, unaudited. MIT licence.

## What works today

- Vault, stream strategy and factory deployed on testnet by one script; addresses and transaction hashes in `deployments/testnet.json`.
- The full flow (create, deposit, invest, earn, withdraw more than deposited) has run on testnet both from the deploy script and through the web app in a browser test.
- Vault maths matches OpenZeppelin's example vault on thousands of random cases; the conformance kit catches five kinds of broken vault.
- CI runs Rust formatting, Clippy, contract builds and tests, TypeScript lint, typecheck, unit tests and production build, and Playwright browser tests; a daily workflow repeats the full flow on live testnet.

## Planned issues

Eighteen starter issues are written up in `docs/issues`, each with context, current behaviour, a definition of done, the files involved and a test plan. They range from medium tasks that fit a first contribution (JUnit output and a GitHub Action for the checker, a chart range selector, CSV export, a fuzz target for the vault maths, Spanish and French translations, a cost report in CI, alerts for proposed strategy changes, a wallet integration guide) to larger pieces of protocol work (a performance fee with a high-water mark, a Blend lending strategy, multi-strategy allocation, a withdrawal queue for illiquid strategies, and a depositor allowlist).

## Previous participation

_To be filled in by the maintainers._

## Supporting links (up to 10)

1. Repository README (overview, comparison, quick start): https://github.com/vaultkit-stellar/vaultkit-stellar/blob/main/README.md
2. Testnet deployment record: https://github.com/vaultkit-stellar/vaultkit-stellar/blob/main/deployments/testnet.json
3. Factory on Stellar Expert: https://stellar.expert/explorer/testnet/contract/CBXD7BO6N2FDKTHGWEETFGE6QTOD2RZFWCPDHAPGZTETLYKLSJLI5XII
4. Demo XLM vault on Stellar Expert: https://stellar.expert/explorer/testnet/contract/CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX
5. Smoke-test redeem transaction (more out than in): https://stellar.expert/explorer/testnet/tx/2df47520d13e5695d3cc1f9a448eac87ed851447db48cb8260a11dcff6d6a149
6. Browser-test withdraw transaction: https://stellar.expert/explorer/testnet/tx/c6277cb3893a90376d161e26e24c733b5101452ed59e5561d048488e16f6f416
7. Architecture: https://github.com/vaultkit-stellar/vaultkit-stellar/blob/main/docs/ARCHITECTURE.md
8. Design decisions: https://github.com/vaultkit-stellar/vaultkit-stellar/blob/main/docs/DECISIONS.md
9. Starter issues: https://github.com/vaultkit-stellar/vaultkit-stellar/blob/main/docs/issues/README.md
10. Conformance kit: https://github.com/vaultkit-stellar/vaultkit-stellar/blob/main/crates/vault-conformance/README.md

The repository links work once the repository is public.
