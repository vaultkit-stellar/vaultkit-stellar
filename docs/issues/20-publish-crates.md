# Publish the Rust crates to crates.io

**Complexity:** Medium

## Context

`vault-math`, `vaultkit-strategy-interface` and `vault-conformance` are meant to be reused: the conformance kit in particular is for other vault authors to run in their own `cargo test`. Today they can only be used as `git` dependencies on this repository. The maintainers chose to defer publishing (decision 39 in `docs/DECISIONS.md`).

## Current behaviour

- All three crate names are free on crates.io, and `cargo package` succeeds for `vault-math` and `vaultkit-strategy-interface`. `vault-conformance` can only be packaged once `vault-math` is on crates.io, because it uses `vault-math` as a versioned dev-dependency.
- Each crate has a description, licence, repository, keywords, categories and README.
- `.github/workflows/release.yml` (manual) runs CI, then publishes the three crates in dependency order and skips versions already published. It needs the `CARGO_REGISTRY_TOKEN` repository secret, which is not set.
- `crates/vault-conformance/README.md` shows a `git` dependency.

## What done looks like

- The repository is public, and a crates.io token with the `publish-new` and `publish-update` scopes is stored as the `CARGO_REGISTRY_TOKEN` secret.
- The Release workflow runs green and all three crates are on crates.io at 0.1.0, with docs building on docs.rs.
- `crates/vault-conformance/README.md` shows `vault-conformance = "0.1"`; the "not published yet" note in `docs/DEPLOYMENT.md` is removed; decision 39 is updated; `CHANGELOG.md` gets a 0.1.0 release entry.
- Optional: crates.io trusted publishing set up for this repository and workflow, so the long-lived token can be deleted.

## Files

- `.github/workflows/release.yml`
- `crates/vault-conformance/README.md`
- `docs/DEPLOYMENT.md`
- `docs/DECISIONS.md`
- `CHANGELOG.md`

## How to test

Before publishing: `cargo package -p vault-math` and `cargo package -p vaultkit-strategy-interface`. After publishing: in a new crate, add `vault-conformance = "0.1"` as a dev-dependency, run the example from its README against a vault and check that `cargo test` passes. Re-running the Release workflow should skip all three crates.
