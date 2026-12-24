# @vaultkit-stellar/sdk

TypeScript client for VaultKit vaults on Stellar **testnet** (unaudited). It
works with any SEP-56 vault for the standard functions, and adds VaultKit's
management calls, the factory, the stream strategy, event decoding and
read-only conformance checks.

This package is not published to npm. Use it from a clone of the repository (a pnpm workspace); see below.

Amounts are always `bigint` in the asset's smallest unit (7 decimals for XLM
and USDC). The SDK never uses floating point.

```ts
import { Invoker, TESTNET, VaultClient, parseAmount, formatAmount } from "@vaultkit-stellar/sdk";

const invoker = new Invoker(TESTNET);
const vault = new VaultClient(invoker, "C...vault");

const info = await vault.info();                       // reads are simulations, no wallet needed
const shares = await vault.previewDeposit(parseAmount("10", 7));

// Writes return an assembled transaction for a wallet to sign.
const tx = await vault.prepareDeposit(parseAmount("10", 7), { receiver: me, from: me, operator: me });
const signed = await wallet.signTransaction(tx.xdr);   // any SEP-43 wallet
const { hash, result } = await invoker.submit<bigint>(signed);
```

## What is included

| Module | Purpose |
| --- | --- |
| `Invoker` | Simulated reads, `prepare` (simulate + assemble), `submit` (send + poll). Throws `RestoreRequiredError` with a restore transaction when contract storage has expired. |
| `VaultClient` | SEP-56 and SEP-41 reads and writes, `vault_info`, snapshots, and admin/manager calls. |
| `checkSlippage` | Re-check a preview just before signing and refuse if it moved against the user beyond a tolerance. |
| `FactoryClient` | List vaults and prepare `create_vault`. |
| `StreamClient` | Read the stream strategy and prepare `fund` (sponsor only). |
| `TokenClient`, `hasTrustline`, `prepareAddTrustline` | Token balances and trustline handling for classic assets such as USDC. |
| `fetchEvents`, `decodeEvent` | Typed vault, factory and strategy events, with the ledger range the RPC still covers. |
| `runChecks` | Read-only checks of a deployed vault. Not an audit. |

## Event history

Stellar RPC keeps events for a limited window (about seven days on testnet).
`fetchEvents` returns `coverage`, the ledger and time range it could see.
Show that range to users rather than implying a full history. Long-term share
price history comes from the vault's own on-chain snapshots (`snapshots()`).

## Development

```sh
pnpm --filter @vaultkit-stellar/sdk build
pnpm --filter @vaultkit-stellar/sdk test   # needs `stellar contract build` at the repository root first
```
