# Compare two vaults side by side

**Complexity:** Medium

## Context

Choosing between vaults means opening two tabs.

## Current behaviour

Vault data is loaded per page by `useAsync` in `apps/web/app/vaults/[id]/page.tsx`.

## What done looks like

- A `/compare?a=…&b=…` page with share price, assets, liquidity, strategy, delay, cap, offset, admin powers and checker summary side by side.
- Selectable from the vault list.

## Files

- `apps/web/app/compare/page.tsx` (new)
- `apps/web/components/VaultList.tsx`

## How to test

Playwright test with the two demo vaults on recorded fixtures.
