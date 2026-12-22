# Architecture

VaultKit is a set of Soroban contracts, two Rust libraries, a TypeScript SDK, a CLI and a web app. There is no backend: the app and the CLI read Stellar RPC directly and the browser wallet signs.

```mermaid
flowchart TB
  subgraph On-chain
    F[Factory] -- deploys --> V[Vault]
    F -- deploys --> S[Stream strategy]
    V -- StrategyInterface --> S
    V -- SEP-41 transfer --> A[(Asset contract)]
    S -- SEP-41 transfer --> A
  end
  subgraph Off-chain
    W[Web app] --> SDK
    CLI --> SDK
    SDK -- simulateTransaction / sendTransaction / getEvents --> RPC[(Testnet RPC)]
  end
  RPC --- F
  RPC --- V
```

## Vault accounting

The vault keeps its own accounting; the OpenZeppelin library is used only for the SEP-41 share token (balances, allowances, total supply, burn).

```text
total_assets = idle (asset balance of the vault) + strategy.total_value(vault)
shares       = floor(assets × (total_supply + 10^offset) ÷ (total_assets + 1))
assets       = floor(shares × (total_assets + 1) ÷ (total_supply + 10^offset))
```

`crates/vault-math` does the conversions with 256-bit intermediate products, so no product of two `i128` values overflows. Deposits and redeems round down for the user; mints and withdraws round up. Previews call the same code as the actions.

`max_withdraw` and `max_redeem` are limited by liquidity: idle assets plus what the strategy says it can return now. A withdrawal larger than the idle balance pulls the difference from the strategy; if the strategy returns less than asked, the call fails instead of paying one depositor at the others' expense.

## Strategy lifecycle

```mermaid
stateDiagram-v2
  [*] --> NoStrategy
  NoStrategy --> Pending: propose_strategy(s)
  Pending --> Active: accept_strategy() after delay
  Pending --> NoStrategy: cancel_strategy()
  Active --> Pending2: propose_strategy(s2 or none)
  Pending2 --> Active: cancel_strategy()
  Pending2 --> Active2: accept_strategy() (old strategy empty)
  Active --> Emergency: emergency_exit()
  Emergency --> Active: end_emergency()
```

- The notice period applies whenever the vault has shares; an empty vault switches at once.
- The delay can only be lengthened, up to 30 days, so depositors can rely on the current value.
- `invest` keeps at least `min_idle_bps` of total assets idle (default 10%).
- `sync` is open to anyone. It records the gain or loss since the last report, emits `synced` and writes a snapshot.

## Storage and TTL

- Instance storage holds configuration and is extended on every state-changing call.
- Snapshots are persistent entries in a 256-slot ring buffer; snapshots within an hour of the previous one replace it, so frequent syncs cannot flush history. Each write extends the entry's TTL to about 120 days.
- The factory stores one persistent record per vault, extended on creation and through `extend_records`.
- If an entry has been archived, simulation returns a restore preamble; the SDK raises `RestoreRequiredError` with a restore transaction and the app asks the user to sign it first.

## Off-chain

- **SDK** (`packages/sdk`): reads are simulations with a throwaway source account; writes are built, simulated, assembled and returned as XDR for the wallet; `submit` sends and polls. One contract call per transaction. Amounts are `bigint` throughout.
- **Events**: `fetchEvents` pages through `getEvents` from the oldest ledger the RPC holds and returns that coverage, so the app never implies older history.
- **Checker**: reads the contract's interface from its wasm (`contractspecv0`), then simulates calls. It never builds a transaction for signing.
- **Web** (`apps/web`): Next.js; every chain call runs in the browser. Stellar Wallets Kit is loaded only on the client.

## Testing layers

1. `vault-math` property tests.
2. Vault tests against OpenZeppelin's example vault on random inputs, plus strategy, loss and permission tests.
3. Conformance kit run against OpenZeppelin's vault, VaultKit's vault and deliberately broken vaults.
4. SDK, CLI and web unit tests.
5. Playwright tests on recorded testnet responses (every push) and on live testnet (daily).
