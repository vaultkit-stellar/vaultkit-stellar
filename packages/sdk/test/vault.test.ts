import { describe, expect, it } from "vitest";
import { arg, isContractAddress, isValidAddress, SimulationError } from "../src/invoker.js";
import { checkSlippage, SlippageError, toVaultInfo } from "../src/vault.js";

const XLM = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";
const G = "GCGUHCEN2XY7EEJHPSXYNXV6VGPU2KRNBDSD2XFFRNFNVBHWKSTFLMIK";

describe("addresses", () => {
  it("accepts G and C addresses and rejects junk", () => {
    expect(isValidAddress(G)).toBe(true);
    expect(isValidAddress(XLM)).toBe(true);
    expect(isValidAddress("GABC")).toBe(false);
    expect(isValidAddress("")).toBe(false);
    expect(isContractAddress(XLM)).toBe(true);
    expect(isContractAddress(G)).toBe(false);
  });
  it("encodes optional addresses as void when empty", () => {
    expect(arg.optionAddress(null).type).toBe("scvVoid");
    expect(arg.optionAddress(G).type).toBe("scvAddress");
  });
});

describe("checkSlippage", () => {
  it("allows moves within tolerance", () => {
    expect(() => checkSlippage(10_000n, 9_950n, 50, true)).not.toThrow();
    expect(() => checkSlippage(10_000n, 10_050n, 50, false)).not.toThrow();
    expect(() => checkSlippage(10_000n, 20_000n, 0, true)).not.toThrow();
  });
  it("rejects moves against the user", () => {
    expect(() => checkSlippage(10_000n, 9_949n, 50, true)).toThrow(SlippageError);
    expect(() => checkSlippage(10_000n, 10_051n, 50, false)).toThrow(SlippageError);
  });
});

describe("SimulationError", () => {
  it("extracts contract error codes", () => {
    expect(new SimulationError("deposit", "HostError: Error(Contract, #405)").contractErrorCode).toBe(405);
    expect(new SimulationError("deposit", "something else").contractErrorCode).toBeUndefined();
  });
});

describe("toVaultInfo", () => {
  it("maps snake_case to camelCase with bigint amounts", () => {
    const info = toVaultInfo({
      asset: XLM, name: "n", symbol: "s", decimals: 10, asset_decimals: 7, offset: 3, admin: G,
      manager: G, has_pending_strategy: false, pending_strategy_eta: 0n, strategy_delay: 86400n,
      min_idle_bps: 1000, deposit_cap: 5n, deposits_paused: false, emergency: false,
      total_assets: 10n, total_supply: 10_000n, idle: 4n, invested: 6n, liquidity: 10n,
    });
    expect(info).toMatchObject({ assetDecimals: 7, strategy: null, pendingAdmin: null, idle: 4n, invested: 6n });
  });
});
