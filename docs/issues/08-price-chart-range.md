# Share price chart range selector

**Complexity:** Medium

## Context

The price chart always shows every point. For older vaults, a week or month view is easier to read.

## Current behaviour

`apps/web/components/PriceChart.tsx` draws all points passed by `apps/web/app/vaults/[id]/page.tsx`.

## What done looks like

- Buttons for 24h, 7d, 30d and All, keyboard accessible, with the selection in the URL query.
- Ranges with fewer than two points show a clear message instead of a misleading line.
- No interpolated points.

## Files

- `apps/web/components/PriceChart.tsx`
- `apps/web/app/vaults/[id]/page.tsx`
- `apps/web/e2e/ui.spec.ts`

## How to test

Add a Playwright test with the recorded fixtures; unit test the filtering.
