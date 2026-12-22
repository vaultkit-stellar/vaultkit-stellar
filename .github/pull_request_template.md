## What and why

<!-- What does this change and why? Link the issue. -->

## How it was tested

<!-- Commands run, new tests, testnet transactions if any. -->

## Checklist

- [ ] `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] `pnpm lint`, `pnpm typecheck`, `pnpm test` and `pnpm build` pass
- [ ] Amounts stay integers; new conversions round in the vault's favour
- [ ] Docs describe only what works; `CHANGELOG.md` updated for user-visible changes
- [ ] No secrets, invented addresses or hashes
