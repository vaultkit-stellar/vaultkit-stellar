import { describe, expect, it } from "vitest";
import { AmountError, applyBps, formatAmount, I128_MAX, parseAmount } from "../src/amounts.js";

describe("formatAmount", () => {
  it("formats with grouping and trims zeros", () => {
    expect(formatAmount(12_345_670_000n, 7)).toBe("1,234.567");
    expect(formatAmount(10_000_000n, 7)).toBe("1");
    expect(formatAmount(1n, 7)).toBe("0.0000001");
    expect(formatAmount(0n, 7)).toBe("0");
    expect(formatAmount(-25_000_000n, 7)).toBe("-2.5");
  });
  it("limits fraction digits without rounding up", () => {
    expect(formatAmount(19_999_999n, 7, 2)).toBe("1.99");
  });
  it("handles i128 max exactly", () => {
    expect(formatAmount(I128_MAX, 0).replace(/,/g, "")).toBe(I128_MAX.toString());
  });
});

describe("parseAmount", () => {
  it("parses decimals into the smallest unit", () => {
    expect(parseAmount("12.5", 7)).toBe(125_000_000n);
    expect(parseAmount("1,000", 7)).toBe(10_000_000_000n);
    expect(parseAmount(".1", 7)).toBe(1_000_000n);
    expect(parseAmount("0.0000001", 7)).toBe(1n);
    expect(parseAmount(" 3 ", 2)).toBe(300n);
  });
  it("rejects bad input", () => {
    for (const bad of ["", "abc", "-1", "1.2.3", "1e5", "0.00000001"]) {
      expect(() => parseAmount(bad, 7)).toThrow(AmountError);
    }
  });
  it("round-trips with formatAmount", () => {
    for (const v of [0n, 1n, 123_456_789n, 10n ** 20n + 7n]) {
      expect(parseAmount(formatAmount(v, 7), 7)).toBe(v);
    }
  });
});

describe("applyBps", () => {
  it("rounds down", () => {
    expect(applyBps(10_000n, 50)).toBe(50n);
    expect(applyBps(199n, 50)).toBe(0n);
  });
});
