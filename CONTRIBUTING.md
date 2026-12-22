# Contributing to VaultKit

Thanks for helping. VaultKit is testnet-only and unaudited; contributions that make it safer, clearer or better tested are especially welcome.

## Find something to work on

Starter issues are written up in [`docs/issues`](docs/issues), each with context, current behaviour, what done looks like, the files involved, how to test it and a complexity estimate. Comment on the issue before starting so two people don't build the same thing.

## Set up

```bash
stellar contract build
cargo test
pnpm install
pnpm build
pnpm test
pnpm --filter web dev
```

You need Rust from `rust-toolchain.toml` (installed automatically by rustup), Stellar CLI 30.1.0, Node 22.12+ (`.nvmrc`) and pnpm 10.

## Before you open a pull request

CI runs all of these and must be green:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
pnpm lint && pnpm typecheck && pnpm test && pnpm build
pnpm --filter web exec playwright test --project=ui --project=mobile
```

If you change what the web app reads from the chain, re-record the browser fixtures (see `docs/DEPLOYMENT.md`).

## Guidelines

- **Amounts are integers.** `i128` in contracts, `bigint` in TypeScript. Never use floating point for an amount.
- **Round in the vault's favour.** Any new conversion needs a property test showing it.
- **One contract call per transaction** in the SDK and app.
- **Docs describe what works today.** Ideas go into issues, not the README.
- **Never invent addresses or hashes.** Every address in docs comes from `deployments/testnet.json`.
- **Never commit secrets.** Keys stay in the Stellar CLI's config or your local `.env`.
- Small commits that build. Explain why in the commit message.
- Add a line to `CHANGELOG.md` under "Unreleased" for user-visible changes.
- Record design choices in `docs/DECISIONS.md`.

## Security issues

Do not open a public issue for a vulnerability. See [SECURITY.md](SECURITY.md).
