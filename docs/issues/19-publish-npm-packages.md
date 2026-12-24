# Publish the SDK and CLI to npm

**Complexity:** Medium

## Context

The TypeScript SDK and the `vaultkit-check` CLI are only usable from a clone of the repository. Publishing them would let other projects `npm install` the SDK and run the checker with `npx`. The maintainers skipped npm for now (decision 38 in `docs/DECISIONS.md`); the `@vaultkit-stellar` npm organisation is already reserved.

## Current behaviour

- `packages/sdk/package.json` and `packages/cli/package.json` are marked `"private": true`, so `npm publish` refuses them.
- `.github/workflows/release.yml` publishes only the Rust crates.
- The package READMEs, `docs/DEPLOYMENT.md` and the web app's `/docs` page say the packages are not on npm.
- The CLI depends on the SDK through `workspace:*`, which pnpm rewrites to the real version when publishing.

## What done looks like

- `private` removed from both packages; `files`, `repository`, `homepage`, `bugs` and `license` checked (they are already set).
- An `npm` job added back to the Release workflow: build, then publish the SDK before the CLI with `pnpm publish --access public`, with npm provenance (`id-token: write`), skipping versions already on the registry.
- The `NPM_TOKEN` repository secret documented in `docs/DEPLOYMENT.md` (a granular token with write access to the `@vaultkit-stellar` scope, from an account with 2FA on), or npm trusted publishing set up once the packages exist.
- The "not on npm" notes replaced with install instructions in the package READMEs, `README.md` and `apps/web/app/docs/page.tsx`; decision 38 updated.
- `npx @vaultkit-stellar/cli <vault>` works against the demo vault in `deployments/testnet.json`.

## Files

- `packages/sdk/package.json`
- `packages/cli/package.json`
- `.github/workflows/release.yml`
- `docs/DEPLOYMENT.md`
- `docs/DECISIONS.md`
- `packages/sdk/README.md`
- `packages/cli/README.md`
- `apps/web/app/docs/page.tsx`

## How to test

Before publishing, run `pnpm --filter @vaultkit-stellar/sdk --filter @vaultkit-stellar/cli pack` and install both tarballs into an empty project; check that the CLI's dependency points at the SDK version, not `workspace:*`, and that `vaultkit-check` runs. After the release, run `npx @vaultkit-stellar/cli@0.1.0 <demo vault address>` and expect exit code 0.
