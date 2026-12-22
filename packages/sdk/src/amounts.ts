/**
 * Amount helpers. All amounts are `bigint` in the asset's smallest unit
 * (stroops for XLM and USDC, 7 decimals). Floating point is never used.
 */

/** Formats `amount` with `decimals` decimals, trimming trailing zeros. */
export function formatAmount(amount: bigint, decimals: number, maxFraction = decimals): string {
  const negative = amount < 0n;
  const abs = negative ? -amount : amount;
  const base = 10n ** BigInt(decimals);
  const whole = abs / base;
  let fraction = (abs % base).toString().padStart(decimals, "0").slice(0, Math.max(0, maxFraction));
  fraction = fraction.replace(/0+$/, "");
  const wholeStr = whole.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return `${negative ? "-" : ""}${wholeStr}${fraction ? `.${fraction}` : ""}`;
}

/**
 * Parses a decimal string such as "12.5" into the smallest unit. Throws on
 * malformed input, negative numbers, or more fraction digits than `decimals`.
 */
export function parseAmount(input: string, decimals: number): bigint {
  const s = input.trim().replace(/,/g, "");
  if (!/^\d+(\.\d*)?$|^\.\d+$/.test(s)) {
    throw new AmountError(`"${input}" is not a valid amount`);
  }
  const [whole = "0", fraction = ""] = s.split(".");
  if (fraction.length > decimals) {
    throw new AmountError(`at most ${decimals} decimal places are allowed`);
  }
  return BigInt(whole || "0") * 10n ** BigInt(decimals) + BigInt(fraction.padEnd(decimals, "0") || "0");
}

export class AmountError extends Error {
  override name = "AmountError";
}

/** `amount * bps / 10000`, rounded down. */
export function applyBps(amount: bigint, bps: number): bigint {
  return (amount * BigInt(bps)) / 10_000n;
}

/** Largest i128 value; VaultKit uses it for "no deposit cap". */
export const I128_MAX = (1n << 127n) - 1n;
