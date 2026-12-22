# Security policy

## Status

VaultKit is **testnet only and unaudited**. No security firm has reviewed it. Do not deploy it with real funds.

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub's **"Report a vulnerability"** button on this repository's Security tab (private vulnerability reporting). Do not open a public issue.

Include:

- the affected contract, package or page and the commit;
- steps to reproduce, ideally a failing test (`contracts/vault/tests` and `crates/vault-conformance` have helpers);
- the impact you expect.

We will acknowledge the report, work on a fix in a private fork, and credit you in the changelog unless you prefer otherwise. Because the contracts are deployed on testnet only, fixes are released by redeploying with `scripts/deploy-testnet.sh`.

## Scope

In scope: `contracts/`, `crates/`, `packages/`, `apps/web`, `scripts/`.

The read-only checker and the conformance kit find some classes of bugs. They are not an audit, and a clean report is not a statement that a vault is safe.
