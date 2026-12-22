"use client";

import { formatAmount, type VaultInfo, type VaultRecord } from "@vaultkit-stellar/sdk";
import Link from "next/link";
import { knownAsset } from "@/lib/deployment";
import { percent, sharePrice } from "@/lib/format";
import { useAsync } from "@/lib/hooks";
import { factoryClient, vaultClient } from "@/lib/sdk";
import { Alert, Badge, ButtonLink, Skeleton } from "./ui";

export interface VaultRow {
  record: VaultRecord;
  info: VaultInfo | null;
}

export function useVaults(limit?: number) {
  return useAsync(async (): Promise<VaultRow[]> => {
    const all = await factoryClient().allVaults();
    // Newest first.
    const records = all.reverse().slice(0, limit ?? all.length);
    return Promise.all(records.map(async (record) => ({ record, info: await vaultClient(record.address).info().catch(() => null) })));
  }, [limit]);
}

export function VaultCard({ row }: { row: VaultRow }) {
  const { record, info } = row;
  const code = knownAsset(record.asset)?.code ?? "tokens";
  return (
    <li>
      <Link href={`/vaults/${record.address}`} className="block h-full rounded-xl border border-slate-200 bg-white p-5 shadow-sm transition hover:border-brand-500 hover:shadow">
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <h2 className="truncate font-semibold">{record.name}</h2>
            <p className="text-sm text-slate-500">
              {record.symbol} · {code}
            </p>
          </div>
          <div className="flex shrink-0 flex-col items-end gap-1">
            {record.strategy || info?.strategy ? <Badge tone="sky">Strategy</Badge> : <Badge>Idle only</Badge>}
            {info?.emergency && <Badge tone="red">Emergency</Badge>}
          </div>
        </div>
        {info ? (
          <dl className="mt-4 grid grid-cols-3 gap-2 text-sm">
            <div>
              <dt className="text-slate-500">Assets</dt>
              <dd className="font-medium tabular-nums">{formatAmount(info.totalAssets, info.assetDecimals, 2)}</dd>
            </div>
            <div>
              <dt className="text-slate-500">Share price</dt>
              <dd className="font-medium tabular-nums">{sharePrice(info.totalAssets, info.totalSupply, info.offset, info.assetDecimals)}</dd>
            </div>
            <div>
              <dt className="text-slate-500">Invested</dt>
              <dd className="font-medium tabular-nums">{percent(info.invested, info.totalAssets)}</dd>
            </div>
          </dl>
        ) : (
          <p className="mt-4 text-sm text-slate-500">Details unavailable right now.</p>
        )}
      </Link>
    </li>
  );
}

export function VaultGrid({ limit }: { limit?: number }) {
  const vaults = useVaults(limit);
  if (vaults.loading && !vaults.data) {
    return (
      <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3" aria-busy>
        {[0, 1, 2].map((i) => (
          <li key={i}>
            <Skeleton className="h-36 w-full" />
          </li>
        ))}
        <span className="sr-only">Loading vaults</span>
      </ul>
    );
  }
  if (vaults.error) {
    return (
      <Alert kind="error" title="Could not reach Stellar testnet">
        {vaults.error}{" "}
        <button type="button" className="underline" onClick={vaults.reload}>
          Try again
        </button>
      </Alert>
    );
  }
  if (!vaults.data?.length) {
    return (
      <div className="rounded-xl border border-dashed border-slate-300 bg-white p-8 text-center">
        <p className="font-medium">No vaults yet.</p>
        <p className="mt-1 text-sm text-slate-500">Be the first to create one on testnet.</p>
        <div className="mt-4">
          <ButtonLink href="/create">Create a vault</ButtonLink>
        </div>
      </div>
    );
  }
  return (
    <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3" data-testid="vault-list">
      {vaults.data.map((row) => (
        <VaultCard key={row.record.address} row={row} />
      ))}
    </ul>
  );
}
