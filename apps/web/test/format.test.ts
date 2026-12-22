import { describe, expect, it } from "vitest";
import { formatDuration, isNoCap, percent, sharePrice, sharePriceScaled, short } from "@/lib/format";

describe("sharePrice", () => {
  it("matches the contract's convert_to_assets for one share", () => {
    // Demo vault values: 250.35 XLM, 125 shares with offset 3 (10 decimals).
    expect(sharePrice(2_503_359_056n, 1_250_000_000_000n, 3, 7)).toBe("2.0026872");
    expect(sharePrice(0n, 0n, 3, 7)).toBe("1");
    expect(sharePrice(1_000_000_000n, 1_000_000_000n, 0, 7)).toBe("1");
  });
  it("scales for charts", () => {
    expect(sharePriceScaled(999_999_999n, 999_999_999n, 0)).toBe(1_000_000_000_000n);
    expect(sharePriceScaled(999_999_999n, 1_000_000_000n, 0)).toBe(999_999_999_000n);
  });
});

describe("percent", () => {
  it("formats tenths and handles zero totals", () => {
    expect(percent(1n, 3n)).toBe("33.3%");
    expect(percent(5n, 0n)).toBe("0%");
    expect(percent(10n, 10n)).toBe("100.0%");
  });
});

describe("helpers", () => {
  it("shortens addresses", () => {
    expect(short("GCGUHCEN2XY7EEJHPSXYNXV6VGPU2KRNBDSD2XFFRNFNVBHWKSTFLMIK")).toBe("GCGU…LMIK");
  });
  it("formats durations", () => {
    expect(formatDuration(86_400n)).toBe("1 day");
    expect(formatDuration(90_000)).toBe("1 day 1 hour");
    expect(formatDuration(120)).toBe("2 minutes");
  });
  it("detects no cap", () => {
    expect(isNoCap((1n << 127n) - 1n)).toBe(true);
    expect(isNoCap(10n)).toBe(false);
  });
});
