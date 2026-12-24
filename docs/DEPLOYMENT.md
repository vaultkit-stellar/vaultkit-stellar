# Deployment

VaultKit runs on Stellar **testnet only**. Nothing here deploys to mainnet.

## Contracts: one command

```bash
./scripts/deploy-testnet.sh
```

Requirements: Stellar CLI 30.1.0, `jq`, and the Rust toolchain from `rust-toolchain.toml`.

The script:

1. builds the contracts with `stellar contract build` and uploads the vault, stream strategy and factory code;
2. deploys the factory;
3. creates the demo XLM vault (offset 3, cap 1,000,000 XLM, with a stream strategy) and the demo USDC vault (offset 2, cap 100,000 USDC, no strategy);
4. runs the main flow as a smoke test: deposit 100 XLM, invest 80, fund a short reward stream, wait, sync, redeem, and fails unless more comes out than went in;
5. leaves the XLM vault with a 250 XLM deposit and a 90-day, 200 XLM reward stream;
6. writes every address and transaction hash to `deployments/testnet.json`.

Options (environment variables):

| Variable | Default | Meaning |
| --- | --- | --- |
| `VAULTKIT_DEPLOYER` | `vaultkit-deployer` | Stellar CLI identity that deploys and administers |
| `VAULTKIT_DEMO_USER` | `vaultkit-demo-user` | Stellar CLI identity used for the smoke test |
| `STREAM_WAIT` | `120` | Seconds the smoke-test stream runs |

Keys are created and funded with Friendbot if missing. They live in the Stellar CLI's own configuration directory, never in this repository.

Testnet is reset from time to time. After a reset, rerun the script and commit the new `deployments/testnet.json`; the web app, the docs page and the end-to-end tests read addresses from it. The README's address table must be updated from the same file. After a redeploy, re-record the browser test fixtures:

```bash
E2E_RPC=record pnpm --filter web exec playwright test --project=ui --project=mobile --workers=1
```

## Web app

The app is static except for `/vaults/[id]`, and has no server-side state: browsers call Stellar RPC directly. It is meant for Vercel:

- Root directory: `apps/web`. The framework, install command and build command are in `apps/web/vercel.json` (Next.js; `pnpm install --frozen-lockfile`; build the SDK, then the app).
- Environment variables: none needed. `NEXT_PUBLIC_RPC_URL` and `NEXT_PUBLIC_FACTORY_ID` can override the defaults (see `.env.example`). Never set `NEXT_PUBLIC_VK_TEST_WALLET` in production.

The hosted demo is at https://vaultkit-stellar.vercel.app (Vercel project `vaultkit-stellar`, Node 22). It was deployed from `main` with the Vercel CLI. Until the Vercel GitHub integration is installed on the `vaultkit-stellar` organisation and connected to the project, redeploy by hand from a clean checkout: `vercel deploy --prod` with a `.vercel/project.json` that names the project. Once it is connected, every push to `main` deploys.

## Packages

The crates (`vault-math`, `vaultkit-strategy-interface`, `vault-conformance`) are released by the **Release** workflow (`.github/workflows/release.yml`), run by hand from the Actions tab. It runs the full CI first, then publishes the crates in dependency order. Versions that are already published are skipped, so a failed run can be re-run. It needs one repository secret, `CARGO_REGISTRY_TOKEN` (a crates.io API token with the `publish-new` and `publish-update` scopes), set under Settings → Secrets and variables → Actions. The crates have not been published yet; until they are, depend on them from the repository with a `git` dependency.

The TypeScript packages (`packages/sdk`, `packages/cli`) are not published to npm; they are marked `private` and used from a clone of the repository.
