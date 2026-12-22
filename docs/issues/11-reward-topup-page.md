# Reward stream top-up page

**Complexity:** Medium

## Context

Sponsors fund the stream from the vault page. A dedicated page could show every stream a sponsor funds and its schedule.

## Current behaviour

`apps/web/components/StrategyPanel.tsx` shows a fund form only when the connected wallet is the sponsor.

## What done looks like

- A `/sponsor` page listing the stream strategies where the connected account is the sponsor, with remaining rewards, end date and a top-up form.
- A preview of the new daily rate before signing.

## Files

- `apps/web/app/sponsor/page.tsx` (new)
- `packages/sdk/src/stream.ts`
- `apps/web/components/Header.tsx`

## How to test

Playwright test with recorded fixtures; live test that funds a stream from the new page.
