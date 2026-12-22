# JUnit output from the CLI

**Complexity:** Medium

## Context

CI systems display JUnit XML natively. The checker prints text or JSON only.

## Current behaviour

`packages/cli/src/cli.ts` supports `--json`; formatting lives in `packages/cli/src/format.ts`.

## What done looks like

- `--junit <file>` writes one test case per check item; FAIL becomes a failure, WARN a test case with system-out, INFO skipped or omitted (documented).
- Exit codes are unchanged.

## Files

- `packages/cli/src/cli.ts`
- `packages/cli/src/format.ts`
- `packages/cli/test/format.test.ts`
- `packages/cli/README.md`

## How to test

Unit test the XML for a report with each status; validate it with a JUnit schema or parser in the test.
