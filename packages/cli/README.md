# @vaultkit-stellar/cli

`vaultkit-check` runs read-only checks of a deployed SEP-56 vault on Stellar
**testnet**. Every check is a simulation: the tool never signs or submits a
transaction. **It is not an audit.** A clean report means the vault behaved
as the standard describes for the inputs tried, nothing more.

This package is not published to npm. Use it from a clone of the repository (a pnpm workspace); see below.

```sh
vaultkit-check <vault-contract-id>          # human-readable report
vaultkit-check <vault-contract-id> --json   # machine-readable
vaultkit-check <vault-contract-id> --rpc-url https://soroban-testnet.stellar.org
```

Exit codes: `0` no failed checks, `1` at least one check failed, `2` bad
arguments or the RPC could not be reached.

## What it checks

- **Interface**: the 17 SEP-56 functions with the exact parameter names and
  types, read from the contract's own interface; SEP-41 share token functions.
- **Events**: `deposit` and `withdraw` declare the standard topics
  (`operator, from, receiver` and `operator, receiver, owner`) and carry
  `assets` and `shares`.
- **Consistency**: non-negative totals, share decimals versus asset decimals,
  zero in gives zero out, negative amounts are rejected, an empty account can
  withdraw nothing.
- **Rounding**: for several amounts, previews round in the vault's favour and
  a deposit followed by a redeem never returns more than was put in.
- **VaultKit extensions** (when the vault exposes `vault_info`): idle plus
  invested equals total assets, available liquidity, admin powers, pending
  strategy changes, emergency mode, and that the strategy reports the same
  asset and value as the vault.

Checks that need state changes (authorization, real deposits, donation
attacks) cannot be done read-only; they are in the Rust conformance kit,
`crates/vault-conformance`.

## Development

From the repository root, run `pnpm build`, then:

```sh
node packages/cli/dist/cli.js CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX
```
