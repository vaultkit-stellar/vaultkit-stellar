import { AmountError, SimulationError, SlippageError } from "@vaultkit-stellar/sdk";
import { describe, expect, it } from "vitest";
import { describeError } from "@/lib/errors";

describe("describeError", () => {
  it("explains vault contract errors", () => {
    expect(describeError(new SimulationError("deposit", "HostError: Error(Contract, #405)"))).toMatch(/more than the vault accepts/);
    expect(describeError(new SimulationError("invest", "Error(Contract, #1005)"))).toMatch(/minimum/);
  });
  it("explains slippage and amount errors", () => {
    expect(describeError(new SlippageError(10n, 5n))).toMatch(/price moved/i);
    expect(describeError(new AmountError("bad"))).toBe("bad");
  });
  it("explains missing accounts and wallet cancellations", () => {
    expect(describeError(new Error("Account not found: G..."))).toMatch(/Friendbot/);
    expect(describeError(new Error("User rejected the request"))).toMatch(/cancelled/);
  });
});
