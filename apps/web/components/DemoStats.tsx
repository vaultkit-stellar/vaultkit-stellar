"use client";

import { formatAmount } from "@vaultkit-stellar/sdk";
import Link from "next/link";
import { DEMO_VAULT } from "@/lib/deployment";
import { percent, sharePrice } from "@/lib/format";
import { useAsync } from "@/lib/hooks";
import { vaultClient } from "@/lib/sdk";
import { Alert, Skeleton, Stat } from "./ui";

/** Live numbers from the demo vault, read from testnet without a wallet. */
export function DemoStats() {
  const info = useAsync(() => vaultClient(DEMO_VAULT).info(), [], { refreshMs: 30_000 });
  const v = info.data;
  return (
    <div className="rounded-2xl border border-slate-200 bg-white p-6 shadow-sm">
      <div className="flex items-center justify-between">
        <h2 className="font-semibold">Demo vault, live from testnet</h2>
        <span className="flex items-center gap-1 text-xs text-slate-500">
          <span aria-hidden className={`h-2 w-2 rounded-full ${info.error ? "bg-red-500" : "bg-emerald-500"}`} /> {info.error ? "offline" : "live"}
        </span>
      </div>
      {info.error && !v ? (
        <div className="mt-4">
          <Alert kind="error">Could not reach testnet: {info.error}</Alert>
        </div>
      ) : (
        <dl className="mt-4 grid grid-cols-2 gap-4" data-testid="demo-stats">
          <Stat label="Total assets" value={v ? `${formatAmount(v.totalAssets, v.assetDecimals, 2)} XLM` : <Skeleton />} />
          <Stat label="Share price" value={v ? sharePrice(v.totalAssets, v.totalSupply, v.offset, v.assetDecimals) : <Skeleton />} hint="XLM per share" />
          <Stat label="In the strategy" value={v ? percent(v.invested, v.totalAssets) : <Skeleton />} />
          <Stat label="Withdrawable now" value={v ? percent(v.liquidity, v.totalAssets > 0n ? v.totalAssets : 1n) : <Skeleton />} />
        </dl>
      )}
      <p className="mt-4 text-xs text-slate-500">
        The demo strategy pays a reward stream funded by the deployer, so the share price rises slowly. <Link href={`/vaults/${DEMO_VAULT}`} className="underline">See the vault</Link>.
      </p>
    </div>
  );
}
