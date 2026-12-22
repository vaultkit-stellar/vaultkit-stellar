import { rpc, scValToNative, xdr } from "@stellar/stellar-sdk";
import type { Invoker } from "./invoker.js";

interface EventMeta {
  id: string;
  contractId: string;
  ledger: number;
  ledgerClosedAt: string;
  txHash: string;
}

export type VaultEvent = EventMeta &
  (
    | { type: "deposit"; operator: string; from: string; receiver: string; assets: bigint; shares: bigint }
    | { type: "withdraw"; operator: string; receiver: string; owner: string; assets: bigint; shares: bigint }
    | { type: "synced"; gain: bigint; loss: bigint; totalAssets: bigint; totalSupply: bigint }
    | { type: "invested"; strategy: string; amount: bigint }
    | { type: "divested"; strategy: string; amount: bigint }
    | { type: "strategy_proposed"; strategy: string | null; eta: bigint }
    | { type: "strategy_changed"; old: string | null; new: string | null }
    | { type: "strategy_cancelled"; strategy: string | null }
    | { type: "emergency_exit"; recovered: bigint; leftInStrategy: bigint }
    | { type: "emergency_ended" }
    | { type: "deposit_cap_set"; cap: bigint }
    | { type: "deposits_paused"; paused: boolean }
    | { type: "manager_set"; manager: string }
    | { type: "min_idle_set"; bps: number }
    | { type: "strategy_delay_set"; seconds: bigint }
    | { type: "admin_proposed"; admin: string }
    | { type: "admin_changed"; admin: string }
    | { type: "vault_created"; vault: string; asset: string; index: number; admin: string; strategy: string | null }
    | { type: "rewards_funded"; sponsor: string; amount: bigint; carriedOver: bigint; start: bigint; end: bigint }
    | { type: "unknown"; name: string; topics: unknown[]; data: unknown }
  );

type Raw = Record<string, unknown>;
const big = (v: unknown) => BigInt(v as bigint);
const opt = (v: unknown) => (v as string | null | undefined) ?? null;

/** Decodes one contract event from its topics and data. */
export function decodeEvent(meta: EventMeta, topics: xdr.ScVal[], value: xdr.ScVal): VaultEvent {
  const t = topics.map((x) => scValToNative(x) as unknown);
  const name = String(t[0] ?? "");
  const d = (scValToNative(value) ?? {}) as Raw;
  const s = (i: number) => t[i] as string;
  switch (name) {
    case "deposit":
      return { ...meta, type: "deposit", operator: s(1), from: s(2), receiver: s(3), assets: big(d.assets), shares: big(d.shares) };
    case "withdraw":
      return { ...meta, type: "withdraw", operator: s(1), receiver: s(2), owner: s(3), assets: big(d.assets), shares: big(d.shares) };
    case "synced":
      return { ...meta, type: "synced", gain: big(d.gain), loss: big(d.loss), totalAssets: big(d.total_assets), totalSupply: big(d.total_supply) };
    case "invested":
    case "divested":
      return { ...meta, type: name, strategy: s(1), amount: big(d.amount) };
    case "strategy_proposed":
      return { ...meta, type: name, strategy: opt(d.strategy), eta: big(d.eta) };
    case "strategy_changed":
      return { ...meta, type: name, old: opt(d.old), new: opt(d.new) };
    case "strategy_cancelled":
      return { ...meta, type: name, strategy: opt(d.strategy) };
    case "emergency_exit":
      return { ...meta, type: name, recovered: big(d.recovered), leftInStrategy: big(d.left_in_strategy) };
    case "emergency_ended":
      return { ...meta, type: name };
    case "deposit_cap_set":
      return { ...meta, type: name, cap: big(d.cap) };
    case "deposits_paused":
      return { ...meta, type: name, paused: Boolean(d.paused) };
    case "manager_set":
      return { ...meta, type: name, manager: d.manager as string };
    case "min_idle_set":
      return { ...meta, type: name, bps: Number(d.bps) };
    case "strategy_delay_set":
      return { ...meta, type: name, seconds: big(d.seconds) };
    case "admin_proposed":
    case "admin_changed":
      return { ...meta, type: name, admin: d.admin as string };
    case "vault_created":
      return { ...meta, type: name, vault: s(1), asset: s(2), index: Number(d.index), admin: d.admin as string, strategy: opt(d.strategy) };
    case "rewards_funded":
      return { ...meta, type: name, sponsor: s(1), amount: big(d.amount), carriedOver: big(d.carried_over), start: big(d.start), end: big(d.end) };
    default:
      return { ...meta, type: "unknown", name, topics: t, data: d };
  }
}

/** Ledger range covered by a set of events. RPC keeps events for a limited window only. */
export interface Coverage {
  fromLedger: number;
  toLedger: number;
  /** ISO time of the oldest ledger the RPC still has. */
  fromTime: string;
  /** ISO time of the latest ledger. */
  toTime: string;
}

export interface EventPage {
  events: VaultEvent[];
  coverage: Coverage;
}

function unixToIso(seconds: string | number): string {
  const n = Number(seconds);
  return Number.isFinite(n) && n > 0 ? new Date(n * 1000).toISOString() : "";
}

/** Ledger sequence encoded in a getEvents cursor (TOID in the high 32 bits). */
export function cursorLedger(cursor: string): number {
  const toid = cursor.split("-")[0] ?? "0";
  return Number(BigInt(toid) >> 32n);
}

/**
 * Fetches every event the RPC still has for `contractIds`, oldest first.
 * The result says which period is covered, so callers never show invented
 * history for older periods.
 */
export async function fetchEvents(invoker: Invoker, contractIds: string[], maxEvents = 2000): Promise<EventPage> {
  const server = invoker.server;
  const health = await server.getHealth();
  const events: VaultEvent[] = [];
  let cursor: string | undefined;
  let coverage: Coverage | undefined;
  // RPC allows up to 5 contract ids per filter.
  const filters: rpc.Api.EventFilter[] = [];
  for (let i = 0; i < contractIds.length; i += 5) {
    filters.push({ type: "contract", contractIds: contractIds.slice(i, i + 5) });
  }
  for (;;) {
    const req: rpc.Api.GetEventsRequest = cursor
      ? { filters, cursor, limit: 200 }
      : { filters, startLedger: health.oldestLedger + 1, limit: 200 };
    const page = await server.getEvents(req);
    coverage ??= {
      fromLedger: page.oldestLedger,
      toLedger: page.latestLedger,
      fromTime: unixToIso(page.oldestLedgerCloseTime),
      toTime: unixToIso(page.latestLedgerCloseTime),
    };
    for (const e of page.events) {
      events.push(
        decodeEvent(
          {
            id: e.id,
            contractId: e.contractId?.contractId() ?? "",
            ledger: e.ledger,
            ledgerClosedAt: e.ledgerClosedAt,
            txHash: e.txHash,
          },
          e.topic,
          e.value,
        ),
      );
    }
    // RPC scans a bounded ledger window per request and returns a cursor even
    // when the window held no events; keep paging until the latest ledger.
    if (events.length >= maxEvents || !page.cursor || page.cursor === cursor) break;
    if (page.events.length < 200 && cursorLedger(page.cursor) >= page.latestLedger) break;
    cursor = page.cursor;
  }
  return {
    events,
    coverage: coverage ?? { fromLedger: health.oldestLedger, toLedger: health.latestLedger, fromTime: "", toTime: "" },
  };
}
