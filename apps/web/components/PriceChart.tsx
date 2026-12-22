"use client";

import { useId } from "react";

export interface PricePoint {
  /** Unix seconds. */
  time: number;
  /** Share price scaled by 1e12. */
  price: bigint;
  source: "snapshot" | "sync event" | "now";
}

const SCALE = 1_000_000_000_000n;
const toNumber = (p: bigint) => Number((p * 1_000_000n) / SCALE) / 1_000_000;

/** Line chart of share price. Only real points are drawn; nothing is interpolated or invented. */
export function PriceChart({ points, assetCode }: { points: PricePoint[]; assetCode: string }) {
  const titleId = useId();
  if (points.length === 0) {
    return <p className="text-sm text-slate-500">No price data yet.</p>;
  }
  const W = 640;
  const H = 220;
  const pad = { l: 64, r: 12, t: 12, b: 28 };
  const xs = points.map((p) => p.time);
  const ys = points.map((p) => toNumber(p.price));
  const minX = Math.min(...xs);
  const maxX = Math.max(...xs);
  let minY = Math.min(...ys);
  let maxY = Math.max(...ys);
  if (maxY - minY < 1e-9) {
    minY -= Math.max(minY * 0.001, 1e-6);
    maxY += Math.max(maxY * 0.001, 1e-6);
  }
  const x = (t: number) => pad.l + (maxX === minX ? (W - pad.l - pad.r) / 2 : ((t - minX) / (maxX - minX)) * (W - pad.l - pad.r));
  const y = (v: number) => pad.t + (1 - (v - minY) / (maxY - minY)) * (H - pad.t - pad.b);
  const path = points.map((p, i) => `${i ? "L" : "M"}${x(p.time).toFixed(1)},${y(toNumber(p.price)).toFixed(1)}`).join(" ");
  const fmtDate = (t: number) => new Date(t * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  const digits = maxY - minY < 0.001 ? 7 : 4;
  const first = points[0]!;
  const last = points[points.length - 1]!;
  const change = ys[0]! > 0 ? ((ys[ys.length - 1]! - ys[0]!) / ys[0]!) * 100 : 0;

  return (
    <figure>
      <svg viewBox={`0 0 ${W} ${H}`} className="h-auto w-full" role="img" aria-labelledby={titleId}>
        <title id={titleId}>
          {`Share price in ${assetCode} from ${fmtDate(first.time)} to ${fmtDate(last.time)}: ${ys[0]!.toFixed(digits)} to ${ys[ys.length - 1]!.toFixed(digits)} (${change >= 0 ? "+" : ""}${change.toFixed(3)}%), ${points.length} points.`}
        </title>
        {[minY, (minY + maxY) / 2, maxY].map((v) => (
          <g key={v}>
            <line x1={pad.l} x2={W - pad.r} y1={y(v)} y2={y(v)} stroke="#e2e8f0" />
            <text x={pad.l - 6} y={y(v) + 4} textAnchor="end" fontSize="11" fill="#64748b">
              {v.toFixed(digits)}
            </text>
          </g>
        ))}
        <text x={pad.l} y={H - 8} fontSize="11" fill="#64748b">
          {fmtDate(minX)}
        </text>
        <text x={W - pad.r} y={H - 8} fontSize="11" fill="#64748b" textAnchor="end">
          {fmtDate(maxX)}
        </text>
        <path d={path} fill="none" stroke="var(--color-brand-600)" strokeWidth="2" />
        {points.map((p) => (
          <circle key={`${p.time}-${p.source}`} cx={x(p.time)} cy={y(toNumber(p.price))} r={p.source === "now" ? 4 : 3} fill={p.source === "now" ? "var(--color-brand-700)" : "white"} stroke="var(--color-brand-600)" strokeWidth="2">
            <title>{`${new Date(p.time * 1000).toLocaleString()}: ${toNumber(p.price).toFixed(7)} ${assetCode} (${p.source})`}</title>
          </circle>
        ))}
      </svg>
      <figcaption className="mt-2 text-xs text-slate-500">
        Value of one whole share in {assetCode}. Points are on-chain snapshots (written on each sync and strategy change), sync events the RPC still holds, and the live value now.
      </figcaption>
    </figure>
  );
}
