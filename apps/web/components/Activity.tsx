"use client";

import { formatAmount, type Coverage, type VaultEvent } from "@vaultkit-stellar/sdk";
import { formatDate, short } from "@/lib/format";
import { ExplorerLink, Skeleton } from "./ui";

function describe(e: VaultEvent, d: number, sd: number, code: string): string {
  const a = (v: bigint) => `${formatAmount(v, d, 4)} ${code}`;
  switch (e.type) {
    case "deposit":
      return `${short(e.from)} deposited ${a(e.assets)} for ${formatAmount(e.shares, sd, 4)} shares`;
    case "withdraw":
      return `${short(e.owner)} withdrew ${a(e.assets)} by burning ${formatAmount(e.shares, sd, 4)} shares`;
    case "synced":
      return e.loss > 0n ? `Sync recorded a loss of ${a(e.loss)}` : `Sync recorded a gain of ${a(e.gain)}`;
    case "invested":
      return `Invested ${a(e.amount)} in the strategy`;
    case "divested":
      return `Divested ${a(e.amount)} from the strategy`;
    case "strategy_proposed":
      return e.strategy ? `Strategy ${short(e.strategy)} proposed, can be accepted ${formatDate(e.eta)}` : `Removal of the strategy proposed, can be accepted ${formatDate(e.eta)}`;
    case "strategy_changed":
      return e.new ? `Strategy changed to ${short(e.new)}` : "Strategy removed";
    case "strategy_cancelled":
      return "Pending strategy change cancelled";
    case "emergency_exit":
      return `Emergency exit: recovered ${a(e.recovered)}, ${a(e.leftInStrategy)} left in the strategy`;
    case "emergency_ended":
      return "Emergency mode ended";
    case "deposit_cap_set":
      return e.cap >= (1n << 127n) - 1n ? "Deposit cap removed" : `Deposit cap set to ${a(e.cap)}`;
    case "deposits_paused":
      return e.paused ? "Deposits paused" : "Deposits resumed";
    case "manager_set":
      return `Manager set to ${short(e.manager)}`;
    case "min_idle_set":
      return `Minimum idle set to ${e.bps / 100}%`;
    case "strategy_delay_set":
      return `Strategy delay set to ${Number(e.seconds) / 3600} hours`;
    case "admin_proposed":
      return `Admin handover to ${short(e.admin)} proposed`;
    case "admin_changed":
      return `Admin changed to ${short(e.admin)}`;
    case "rewards_funded":
      return `Sponsor funded ${a(e.amount)} of rewards until ${formatDate(e.end)}`;
    case "vault_created":
      return "Vault created";
    case "unknown":
      return e.name === "transfer" ? "Share transfer" : e.name === "approve" ? "Share approval" : e.name === "burn" ? "Shares burned" : `Event "${e.name}"`;
    default:
      return "Event";
  }
}

const HIDDEN = new Set(["strategy_deposit", "strategy_withdraw"]);

export function Activity({ events, coverage, loading, error, decimals, shareDecimals, code }: { events?: VaultEvent[]; coverage?: Coverage; loading: boolean; error: string | null; decimals: number; shareDecimals: number; code: string }) {
  if (loading && !events) {
    return (
      <div className="space-y-2" aria-busy>
        <Skeleton className="h-5 w-full" />
        <Skeleton className="h-5 w-5/6" />
        <Skeleton className="h-5 w-4/6" />
        <span className="sr-only">Loading activity</span>
      </div>
    );
  }
  if (error) return <p className="text-sm text-red-700">Could not load activity: {error}</p>;
  const shown = (events ?? []).filter((e) => !(e.type === "unknown" && HIDDEN.has(e.name))).slice().reverse();
  return (
    <div>
      {coverage && (
        <p className="mb-3 text-xs text-slate-500" data-testid="activity-coverage">
          The testnet RPC keeps events for about a week. Showing ledgers {coverage.fromLedger.toLocaleString()} to {coverage.toLedger.toLocaleString()}
          {coverage.fromTime ? ` (${formatDate(coverage.fromTime)} to ${formatDate(coverage.toTime)})` : ""}. Older activity is not shown here.
        </p>
      )}
      {shown.length === 0 ? (
        <p className="text-sm text-slate-500">No activity in this period.</p>
      ) : (
        <ul className="divide-y divide-slate-100">
          {shown.map((e) => (
            <li key={e.id} className="flex flex-col gap-1 py-2 text-sm sm:flex-row sm:items-center sm:justify-between">
              <span>{describe(e, decimals, shareDecimals, code)}</span>
              <span className="flex shrink-0 gap-3 text-xs text-slate-500">
                <time dateTime={e.ledgerClosedAt}>{formatDate(e.ledgerClosedAt)}</time>
                <ExplorerLink kind="tx" id={e.txHash} label="tx" />
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
