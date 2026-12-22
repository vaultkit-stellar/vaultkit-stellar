import type { CheckReport } from "@vaultkit-stellar/sdk";
import { describe, expect, it } from "vitest";
import { exitCode, formatReport, toJson } from "../src/format.js";

const base: CheckReport = {
  vault: "CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX",
  network: "testnet",
  checkedAt: "2026-12-22T00:00:00.000Z",
  latestLedger: 1,
  items: [
    { id: "fn:deposit", group: "interface", title: "SEP-56 deposit", status: "pass", detail: "" },
    { id: "rounding", group: "rounding", title: "Rounding favours the vault", status: "fail", detail: "preview_deposit(7) = 8 > convert_to_shares = 7" },
  ],
  summary: { pass: 1, fail: 1, warn: 0, info: 0 },
  vaultKit: null,
  disclaimer: "These read-only checks ... are not a security audit.",
};

describe("formatReport", () => {
  it("groups results and ends with the disclaimer", () => {
    const out = formatReport(base);
    expect(out).toContain("Interface\n  PASS  SEP-56 deposit");
    expect(out).toContain("FAIL  Rounding favours the vault - preview_deposit(7)");
    expect(out).toContain("1 passed, 1 failed");
    expect(out.trimEnd().endsWith("not a security audit.")).toBe(true);
  });
});

describe("exitCode", () => {
  it("is 1 when a check failed and 0 otherwise", () => {
    expect(exitCode(base)).toBe(1);
    expect(exitCode({ ...base, summary: { pass: 2, fail: 0, warn: 3, info: 1 } })).toBe(0);
  });
});

describe("toJson", () => {
  it("writes bigints as strings", () => {
    const json = toJson({ ...base, vaultKit: { totalAssets: 5n } as unknown as CheckReport["vaultKit"] });
    expect(JSON.parse(json).vaultKit.totalAssets).toBe("5");
  });
});
