# GitHub Action for the checker

**Complexity:** Medium

## Context

Teams deploying vaults to testnet want the checker in their pipeline without writing glue.

## Current behaviour

The CLI exists (`packages/cli`) but is not packaged as an action.

## What done looks like

- An action (composite or JavaScript) in `action/` or a separate repository, taking `vault` and optional `rpc-url` inputs, failing the job on FAIL items and writing a job summary.
- An example workflow in the README.

## Files

- `action/action.yml` (new)
- `packages/cli/README.md`

## How to test

Run the action in this repository's live workflow against the demo vaults from `deployments/testnet.json`.
