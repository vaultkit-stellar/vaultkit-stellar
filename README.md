# VaultKit

Safe tokenized vaults for Stellar: SEP-56 vault contracts with pluggable strategies, a conformance kit, a read-only checker, a TypeScript SDK and a web app. **Testnet, unaudited.**

[![CI](https://github.com/vaultkit-stellar/vaultkit-stellar/actions/workflows/ci.yml/badge.svg)](https://github.com/vaultkit-stellar/vaultkit-stellar/actions/workflows/ci.yml) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-green.svg)](LICENSE)

> **Status: testnet, unaudited.** Do not use VaultKit with real funds. No audit has been done. The demo vault's yield is a reward stream paid by a sponsor, not lending income.

## On testnet now

**Live demo: [https://vaultkit-stellar.vercel.app](https://vaultkit-stellar.vercel.app)** (testnet; browsing needs no wallet, depositing needs a testnet wallet such as Freighter).

All addresses come from `scripts/deploy-testnet.sh` and are recorded in [`deployments/testnet.json`](deployments/testnet.json).

| Contract | Address |
| --- | --- |
| Factory | [`CBXD7BO6N2FDKTHGWEETFGE6QTOD2RZFWCPDHAPGZTETLYKLSJLI5XII`](https://stellar.expert/explorer/testnet/contract/CBXD7BO6N2FDKTHGWEETFGE6QTOD2RZFWCPDHAPGZTETLYKLSJLI5XII) |
| Demo XLM vault (stream strategy) | [`CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX`](https://stellar.expert/explorer/testnet/contract/CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX) |
| Demo XLM stream strategy | [`CB646RD2CAPEOTLDPGRZFNSGXIRY3QEJSPL23CH7ANJSK2KRDPDMQSKJ`](https://stellar.expert/explorer/testnet/contract/CB646RD2CAPEOTLDPGRZFNSGXIRY3QEJSPL23CH7ANJSK2KRDPDMQSKJ) |
| Demo USDC vault (no strategy) | [`CDKVMXBCPHWVAOGCQEWPTGR6PK5K65BOH35NLQRFAONWJ7J5GCZIWOI7`](https://stellar.expert/explorer/testnet/contract/CDKVMXBCPHWVAOGCQEWPTGR6PK5K65BOH35NLQRFAONWJ7J5GCZIWOI7) |

The full flow has been run on testnet:

- The deploy script's smoke test deposited 100 XLM, invested in the stream strategy, let rewards accrue, synced and redeemed **104.9999999 XLM**: [redeem transaction](https://stellar.expert/explorer/testnet/tx/2df47520d13e5695d3cc1f9a448eac87ed851447db48cb8260a11dcff6d6a149).
- The live browser test created a new vault through the web app, deposited 100 XLM, invested, funded rewards, synced and withdrew **100.0081021 XLM**: [withdraw transaction](https://stellar.expert/explorer/testnet/tx/c6277cb3893a90376d161e26e24c733b5101452ed59e5561d048488e16f6f416).

![Vault page of the demo XLM vault on testnet](docs/images/vault-page.png)

## What it does

1. **Create a vault**: a wizard picks the asset (XLM, USDC or any SEP-41 token), name, deposit cap, decimals offset and strategy, and explains the risk of each choice. The factory deploys the vault, and optionally a stream strategy, in one transaction.
2. **Deposit and withdraw**: live previews from the vault itself; the preview is checked again just before signing, with a tolerance you choose; trustline, Friendbot funding and expired-storage restore steps are handled.
3. **Strategies**: invest, divest, sync and emergency exit, all visible on the vault page. Strategy changes wait out a notice period (24 hours by default, can only grow).
4. **Vault page**: share price history from on-chain snapshots, idle versus invested, cap used, strategy details, admin powers, pending changes and recent activity, with the period the RPC covers.
5. **Conformance kit**: a Rust crate that runs SEP-56 checks against your vault contract in tests, including authorization, events, rounding and donation attacks, and proves it catches broken vaults.
6. **Checker**: a read-only CLI and web page that compares a deployed vault with SEP-56 using simulations. It never signs anything. It is not an audit.

## How it compares

| | VaultKit | [OpenZeppelin `stellar-tokens` vault](https://github.com/OpenZeppelin/stellar-contracts) | [sep56-vault-guard (Aegis Vault)](https://github.com/SkyBreak1927/sep56-vault-guard) |
| --- | --- | --- | --- |
| What it is | Vault contract, strategies, factory, conformance kit, checker, SDK and app | Library building block for SEP-56 vaults | Conformance and security checker for deployed vaults |
| Vault accounting | Its own: idle balance plus strategy value, with liquidity-aware `max_withdraw` | Assets held by the vault contract | n/a |
| Strategies | Pluggable interface, stream strategy shipped | Not included | n/a |
| Checks a deployed vault | Read-only simulations, never writes | n/a | Calls deposit, mint, withdraw and redeem on the target vault with your testnet funds (per its README) |
| Checks your contract in tests | Conformance kit runs in `cargo test` | Library's own test suite | n/a |

VaultKit uses OpenZeppelin's library for the share token (SEP-41) and its tests compare VaultKit's maths with OpenZeppelin's example vault on thousands of random cases. The OpenZeppelin library is the more mature choice if you only need a plain vault. sep56-vault-guard exercises real state changes on a deployed vault, which VaultKit's read-only checker cannot do; VaultKit does those checks in tests instead.

## Quick start

Requirements: Rust 1.93 (installed by `rust-toolchain.toml`), [Stellar CLI](https://developers.stellar.org/docs/tools/cli) 30.1.0, Node 22.12+ and pnpm 10.

```bash
git clone https://github.com/vaultkit-stellar/vaultkit-stellar.git vaultkit && cd vaultkit
```

```bash
stellar contract build && cargo test
```

```bash
pnpm install && pnpm build && pnpm test
```

```bash
pnpm --filter web dev
```

Open http://localhost:3000. The app reads the testnet deployment from `deployments/testnet.json`; no `.env` is needed. To deploy your own copy to testnet, run `./scripts/deploy-testnet.sh` (see [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md)).

Check any deployed vault from a terminal:

```bash
node packages/cli/dist/cli.js CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX
```

## Architecture

```mermaid
flowchart LR
  subgraph Browser
    App[apps/web<br/>Next.js]
    SDK[packages/sdk]
    Wallet[Stellar Wallets Kit]
  end
  CLI[packages/cli<br/>vaultkit-check] --> SDK
  App --> SDK
  App --> Wallet
  SDK -->|simulate / send| RPC[(Stellar testnet RPC)]
  RPC --> Factory[contracts/factory]
  Factory -->|deploys| Vault[contracts/vault]
  Factory -->|deploys| Stream[contracts/strategy-stream]
  Vault -->|StrategyInterface| Stream
  Vault --> Math[crates/vault-math]
  Vault --> OZ[OpenZeppelin stellar-tokens<br/>share token]
  Kit[crates/vault-conformance] -.tests.-> Vault
```

There is no server: the app and CLI talk to Stellar RPC directly. More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); design choices are in [docs/DECISIONS.md](docs/DECISIONS.md).

| Path | What it is |
| --- | --- |
| `crates/vault-math` | `no_std` share and asset maths with a virtual offset and 256-bit products |
| `crates/strategy-interface` | The interface every strategy implements |
| `crates/vault-conformance` | SEP-56 conformance kit for contract tests |
| `contracts/vault` | The vault: SEP-56, SEP-41 shares, strategy management, snapshots |
| `contracts/strategy-stream` | Holds invested assets and releases sponsor-funded rewards over time |
| `contracts/strategy-lossy` | Test-only strategy that loses money, limits liquidity or short-pays |
| `contracts/factory` | Deploys vaults and stream strategies and lists them |
| `contracts/oz-reference` | Test-only copy of OpenZeppelin's example vault, used for comparison tests |
| `packages/sdk` | TypeScript client: `@vaultkit-stellar/sdk` |
| `packages/cli` | Read-only checker CLI: `@vaultkit-stellar/cli` |
| `apps/web` | Web app |

## Contract reference

### Vault (`contracts/vault`)

Constructor: `__constructor(admin, asset, name, symbol, decimals_offset, deposit_cap)`.

**SEP-56**: `query_asset`, `total_assets`, `convert_to_shares`, `convert_to_assets`, `max_deposit`, `preview_deposit`, `deposit(assets, receiver, from, operator)`, `max_mint`, `preview_mint`, `mint`, `max_withdraw`, `preview_withdraw`, `withdraw(assets, receiver, owner, operator)`, `max_redeem`, `preview_redeem`, `redeem`. Shares are SEP-41 tokens (`balance`, `transfer`, `approve`, `burn`, ...).

**Management**

| Function | Who | What |
| --- | --- | --- |
| `propose_strategy(Option<Address>) -> u64` | admin | Starts a strategy change; returns when it can be accepted. Immediate if the vault has no shares. |
| `accept_strategy()` / `cancel_strategy()` | admin | Applies or drops the pending change. The old strategy must be empty. |
| `invest(amount)` / `divest(amount)` | manager | Moves assets into or out of the strategy. `invest` keeps `min_idle_bps` idle. |
| `sync() -> i128` | anyone | Records gain or loss, stores a snapshot, emits `synced`. |
| `emergency_exit()` / `end_emergency()` | admin | Pulls what the strategy can return and pauses deposits / re-enables investing. |
| `set_deposit_cap`, `pause_deposits`, `set_manager`, `set_min_idle_bps`, `set_strategy_delay`, `propose_admin`, `accept_admin` | admin (new admin for `accept_admin`) | Settings. The delay can only grow, up to 30 days. Withdrawals can never be paused. |

**Views**: `vault_info` (everything at once), `snapshots(start, limit)`, `snapshot_count`, `idle_assets`, `invested_assets`, `available_liquidity`, `admin`, `manager`, `strategy`, `pending_strategy`, `strategy_delay`, `min_idle_bps`, `deposit_cap`, `deposits_paused`, `emergency`, `decimals_offset`, `last_reported_assets`.

**Events**: SEP-56 `deposit` and `withdraw`, plus `strategy_proposed`, `strategy_changed`, `strategy_cancelled`, `invested`, `divested`, `synced`, `emergency_exit`, `emergency_ended`, `deposit_cap_set`, `deposits_paused`, `manager_set`, `min_idle_set`, `strategy_delay_set`, `admin_proposed`, `admin_changed`.

**Errors**: 403–412 match OpenZeppelin's vault errors; 1000–1015 are VaultKit's (see `contracts/vault/src/errors.rs`).

### Strategy interface (`crates/strategy-interface`)

`asset()`, `total_value(vault)`, `max_withdraw(vault)`, `deposit(vault, amount)`, `withdraw(vault, amount, to) -> i128`. Only the vault may call `deposit` and `withdraw`.

### Stream strategy (`contracts/strategy-stream`)

`__constructor(vault, asset, sponsor)`, `fund(amount, end)` (sponsor only; unpaid rewards carry over), `info()`, `stream()`, plus the strategy interface.

### Factory (`contracts/factory`)

`create_vault(admin, asset, name, symbol, offset, deposit_cap, stream_sponsor: Option<Address>) -> VaultRecord`, `vault_count`, `list_vaults(start, limit ≤ 50)`, `get_vault(index)`, `extend_records`, `vault_wasm_hash`, `stream_wasm_hash`.

### SDK and CLI

See [packages/sdk/README.md](packages/sdk/README.md) and [packages/cli/README.md](packages/cli/README.md).

## Tests

| Command | What it covers |
| --- | --- |
| `cargo test -p vault-math` | Property tests (5,000 cases each): rounding direction, previews, monotonicity, round trips |
| `cargo test -p vaultkit-vault` | Comparison with OpenZeppelin's vault on random cases, donation attacks, permissions, events, caps, pauses, snapshots, strategy gains and losses, illiquid strategies, delayed changes, emergency exit |
| `cargo test -p vault-conformance` | The kit passes OpenZeppelin's and VaultKit's vaults and catches five kinds of broken vault |
| `cargo test -p vaultkit-factory -p vaultkit-strategy-stream` | Factory deployment and listing; stream accrual and access control |
| `pnpm test` | SDK, CLI and web unit tests, including the checker against real contract interfaces |
| `pnpm --filter web exec playwright test --project=ui --project=mobile` | Browser tests against recorded testnet responses (no network needed) |
| `pnpm --filter web exec playwright test --project=live` | Create, deposit, earn and withdraw through the UI on live testnet; also runs daily in `.github/workflows/live-testnet.yml` |

Contract tests that load wasm need `stellar contract build` first.

## Known limits and security status

- **Testnet only, unaudited.** Nothing here has been reviewed by a security firm.
- One strategy per vault; no performance fees; no withdrawal queue when a strategy is illiquid.
- The only shipped strategy is the stream strategy, whose yield is paid by its sponsor.
- The RPC keeps events for about a week, so activity older than that is not shown. Share price history comes from up to 256 on-chain snapshots written by `sync` and strategy changes.
- The app formats amounts with the asset's decimals and has been exercised with 7-decimal assets.
- The checker is read-only and is not an audit. Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Starter issues with context, files and test plans are open as [GitHub issues](https://github.com/vaultkit-stellar/vaultkit-stellar/issues) and mirrored in [docs/issues](docs/issues). Please follow the [code of conduct](CODE_OF_CONDUCT.md).

## Licence

[MIT](LICENSE)
