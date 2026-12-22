"use client";

import { fetchEvents, formatAmount, isContractAddress } from "@vaultkit-stellar/sdk";
import Link from "next/link";
import { useParams } from "next/navigation";
import { useMemo } from "react";
import { Activity } from "@/components/Activity";
import { AllocationBar } from "@/components/AllocationBar";
import { DepositWithdraw } from "@/components/DepositWithdraw";
import { ManagePanel } from "@/components/ManagePanel";
import { PriceChart, type PricePoint } from "@/components/PriceChart";
import { StrategyPanel } from "@/components/StrategyPanel";
import { Alert, Badge, ButtonLink, Card, ExplorerLink, Skeleton, Stat } from "@/components/ui";
import { formatDate, formatDuration, isNoCap, percent, sharePrice, sharePriceScaled } from "@/lib/format";
import { useAsync, useNow } from "@/lib/hooks";
import { getInvoker, tokenClient, vaultClient } from "@/lib/sdk";
import { knownAsset } from "@/lib/deployment";

export default function VaultPage() {
  const { id } = useParams<{ id: string }>();
  const valid = isContractAddress(id ?? "");
  const vault = useMemo(() => vaultClient(id), [id]);
  const now = useNow();

  const info = useAsync(() => vault.info(), [id], { enabled: valid, refreshMs: 30_000 });
  const code = useAsync(
    async () => knownAsset(info.data!.asset)?.code ?? (await tokenClient(info.data!.asset).symbol().catch(() => "tokens")),
    [info.data?.asset],
    { enabled: Boolean(info.data) },
  );
  const snapshots = useAsync(() => vault.snapshots(0, 256), [id, info.data?.totalSupply], { enabled: valid && Boolean(info.data) });
  const events = useAsync(
    () => fetchEvents(getInvoker(), info.data?.strategy ? [id, info.data.strategy] : [id]),
    [id, info.data?.strategy, info.data?.totalSupply],
    { enabled: valid && Boolean(info.data) },
  );

  if (!valid) {
    return <Alert kind="error" title="Not a vault address">&quot;{id}&quot; is not a contract address. Vault addresses start with C.</Alert>;
  }
  if (info.error && !info.data) {
    return (
      <Alert kind="error" title="Could not load this vault">
        <p>{info.error}</p>
        <p className="mt-2">
          If this is a SEP-56 vault that VaultKit did not create, the <Link className="underline" href={`/check?vault=${id}`}>checker</Link> can still inspect it.
        </p>
      </Alert>
    );
  }
  const v = info.data;
  if (!v) {
    return (
      <div aria-busy className="space-y-4">
        <Skeleton className="h-9 w-72" />
        <div className="grid gap-4 sm:grid-cols-4">
          {[0, 1, 2, 3].map((i) => (
            <Skeleton key={i} className="h-20 w-full" />
          ))}
        </div>
        <span className="sr-only">Loading vault</span>
      </div>
    );
  }

  const c = code.data ?? "";
  const ad = v.assetDecimals;
  const reload = () => {
    info.reload();
  };
  const points: PricePoint[] = [
    ...(snapshots.data ?? []).filter((s) => s.totalSupply > 0n).map((s) => ({ time: Number(s.timestamp), price: sharePriceScaled(s.totalAssets, s.totalSupply, v.offset), source: "snapshot" as const })),
    ...(events.data?.events ?? [])
      .filter((e) => e.type === "synced" && e.contractId === id)
      .flatMap((e) => (e.type === "synced" && e.totalSupply > 0n ? [{ time: Math.floor(Date.parse(e.ledgerClosedAt) / 1000), price: sharePriceScaled(e.totalAssets, e.totalSupply, v.offset), source: "sync event" as const }] : [])),
  ];
  // A sync writes both a snapshot and an event; keep one point per timestamp.
  const dedup = new Map<number, PricePoint>();
  for (const p of points) if (!dedup.has(p.time) || p.source === "snapshot") dedup.set(p.time, p);
  if (v.totalSupply > 0n) dedup.set(now, { time: now, price: sharePriceScaled(v.totalAssets, v.totalSupply, v.offset), source: "now" });
  const series = [...dedup.values()].sort((a, b) => a.time - b.time);

  const capUsed = isNoCap(v.depositCap) ? null : percent(v.totalAssets, v.depositCap);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <p className="text-sm text-slate-500">
            <Link href="/vaults" className="underline">
              Vaults
            </Link>{" "}
            / {v.symbol}
          </p>
          <h1 className="mt-1 text-2xl font-bold sm:text-3xl" data-testid="vault-name">
            {v.name}
          </h1>
          <div className="mt-2 flex flex-wrap items-center gap-2 text-sm">
            <ExplorerLink kind="contract" id={id} />
            <Badge>{c || "…"}</Badge>
            {v.emergency && <Badge tone="red">Emergency mode</Badge>}
            {v.depositsPaused && <Badge tone="amber">Deposits paused</Badge>}
            {v.hasPendingStrategy && <Badge tone="amber">Strategy change pending</Badge>}
          </div>
        </div>
        <ButtonLink href={`/check?vault=${id}`} variant="secondary">
          Run the checker
        </ButtonLink>
      </div>

      <Card>
        <dl className="grid grid-cols-2 gap-4 md:grid-cols-4">
          <Stat label="Total assets" value={`${formatAmount(v.totalAssets, ad, 2)} ${c}`} />
          <Stat label="Share price" value={<span data-testid="share-price">{sharePrice(v.totalAssets, v.totalSupply, v.offset, ad)}</span>} hint={`${c} per share`} />
          <Stat label="Deposit cap used" value={capUsed ?? "No cap"} hint={capUsed ? `of ${formatAmount(v.depositCap, ad, 0)} ${c}` : undefined} />
          <Stat label="Withdrawable now" value={percent(v.liquidity, v.totalAssets > 0n ? v.totalAssets : 1n)} hint={`${formatAmount(v.liquidity, ad, 2)} ${c}`} />
        </dl>
        <div className="mt-6">
          <AllocationBar idle={v.idle} invested={v.invested} decimals={ad} code={c} />
        </div>
      </Card>

      {v.hasPendingStrategy && (
        <Alert kind="warn" title="Pending strategy change">
          The admin proposed {v.pendingStrategy ? <>switching to <ExplorerLink kind="contract" id={v.pendingStrategy} /></> : "removing the strategy"}. It can be accepted from {formatDate(v.pendingStrategyEta)}. If you disagree, you can withdraw before then.
        </Alert>
      )}

      <div className="grid gap-6 lg:grid-cols-3">
        <div className="space-y-6 lg:col-span-2">
          <Card title="Share price history" id="price">
            {snapshots.loading && !snapshots.data ? <Skeleton className="h-48 w-full" /> : <PriceChart points={series} assetCode={c} />}
            {snapshots.error && <p className="mt-2 text-sm text-red-700">Could not load snapshots: {snapshots.error}</p>}
          </Card>
          <StrategyPanel vaultId={id} info={v} code={c} onDone={reload} />
        </div>
        <div className="space-y-6">
          <DepositWithdraw vaultId={id} info={v} code={c} onDone={reload} />
          <Card title="Admin powers" id="powers">
            <ul className="space-y-2 text-sm text-slate-700">
              <li>
                Change the strategy, with a <strong>{formatDuration(v.strategyDelay)}</strong> notice period. The delay can only grow.
              </li>
              <li>Set the deposit cap and pause deposits. {isNoCap(v.depositCap) ? "No cap is set." : ""}</li>
              <li>Trigger an emergency exit that pulls funds back from the strategy.</li>
              <li>Keep at least {v.minIdleBps / 100}% idle (now) for withdrawals.</li>
              <li>
                <strong>Cannot</strong> pause withdrawals, move depositors&apos; funds or mint shares.
              </li>
            </ul>
            <dl className="mt-4 space-y-1 text-sm">
              <div className="flex justify-between gap-2">
                <dt className="text-slate-500">Admin</dt>
                <dd>
                  <ExplorerLink kind="account" id={v.admin} />
                </dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-slate-500">Manager</dt>
                <dd>
                  <ExplorerLink kind="account" id={v.manager} />
                </dd>
              </div>
              {v.pendingAdmin && (
                <div className="flex justify-between gap-2">
                  <dt className="text-slate-500">Pending admin</dt>
                  <dd>
                    <ExplorerLink kind="account" id={v.pendingAdmin} />
                  </dd>
                </div>
              )}
              <div className="flex justify-between gap-2">
                <dt className="text-slate-500">Share decimals</dt>
                <dd>
                  {v.decimals} (offset {v.offset})
                </dd>
              </div>
            </dl>
          </Card>
        </div>
      </div>

      <ManagePanel vaultId={id} info={v} code={c} onDone={reload} />

      <Card title="Recent activity" id="activity">
        <Activity events={events.data?.events} coverage={events.data?.coverage} loading={events.loading} error={events.error} decimals={ad} shareDecimals={v.decimals} code={c} />
      </Card>
    </div>
  );
}
