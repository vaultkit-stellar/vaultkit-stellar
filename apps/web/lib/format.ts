import { formatAmount } from "@vaultkit-stellar/sdk";

export const short = (addr: string, n = 4) => (addr.length > 2 * n + 3 ? `${addr.slice(0, n)}…${addr.slice(-n)}` : addr);

/** Asset value of one whole share, as a decimal string. */
export function sharePrice(totalAssets: bigint, totalSupply: bigint, offset: number, assetDecimals: number): string {
  // Same formula as the contract: assets = shares * (A + 1) / (S + 10^offset).
  const oneShare = 10n ** BigInt(assetDecimals + offset);
  const assets = (oneShare * (totalAssets + 1n)) / (totalSupply + 10n ** BigInt(offset));
  return formatAmount(assets, assetDecimals, 7);
}

/** Share price as a scaled integer (1e12 = 1.0) for charts. */
export function sharePriceScaled(totalAssets: bigint, totalSupply: bigint, offset: number): bigint {
  return ((totalAssets + 1n) * 10n ** BigInt(offset) * 1_000_000_000_000n) / (totalSupply + 10n ** BigInt(offset));
}

/** Percentage with one decimal, from a ratio of bigints. */
export function percent(part: bigint, whole: bigint): string {
  if (whole <= 0n) return "0%";
  const tenths = (part * 1000n) / whole;
  return `${tenths / 10n}.${tenths % 10n}%`;
}

export function formatDuration(seconds: bigint | number): string {
  let s = Number(seconds);
  if (s <= 0) return "0 seconds";
  const d = Math.floor(s / 86400);
  s -= d * 86400;
  const h = Math.floor(s / 3600);
  s -= h * 3600;
  const m = Math.floor(s / 60);
  const parts = [];
  if (d) parts.push(`${d} day${d === 1 ? "" : "s"}`);
  if (h) parts.push(`${h} hour${h === 1 ? "" : "s"}`);
  if (m && !d) parts.push(`${m} minute${m === 1 ? "" : "s"}`);
  return parts.join(" ") || `${s} seconds`;
}

export function formatDate(unixSeconds: bigint | number | string): string {
  const ms = typeof unixSeconds === "string" ? Date.parse(unixSeconds) : Number(unixSeconds) * 1000;
  return new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

export function isNoCap(cap: bigint): boolean {
  return cap >= (1n << 127n) - 1n;
}
