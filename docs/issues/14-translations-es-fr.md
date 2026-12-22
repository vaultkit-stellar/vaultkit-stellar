# Spanish and French translations

**Complexity:** Medium

## Context

Stellar has large Spanish- and French-speaking communities.

## Current behaviour

All UI text is in English inside the components.

## What done looks like

- Text moved to message files; English, Spanish and French available with a language switch that persists.
- Number and date formatting follows the locale, but amounts stay exact (no float conversion).
- The "testnet, unaudited" warning is present in every language.

## Files

- `apps/web/**`

## How to test

Playwright tests run the main pages in each language.
