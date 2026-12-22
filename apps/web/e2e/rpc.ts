/**
 * Record and replay of Stellar RPC traffic for the UI tests, so pull request
 * CI never depends on testnet. Responses are real: they were recorded from
 * testnet with `E2E_RPC=record`. Requests are matched by JSON-RPC method and
 * parameters; for simulations, by the contract call inside the transaction
 * (the throwaway source account and sequence number are ignored).
 */
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { TransactionBuilder, type xdr } from "@stellar/stellar-sdk";
import type { Page } from "@playwright/test";

const FIXTURE = fileURLToPath(new URL("./fixtures/rpc.json", import.meta.url));
const RPC = "https://soroban-testnet.stellar.org";
const PASSPHRASE = "Test SDF Network ; September 2015";
export const MODE = process.env.E2E_RPC === "record" ? "record" : "replay";

type Store = Record<string, unknown>;
let store: Store | null = null;
function load(): Store {
  store ??= existsSync(FIXTURE) ? (JSON.parse(readFileSync(FIXTURE, "utf8")) as Store) : {};
  return store;
}
export function save(): void {
  if (MODE === "record" && store) {
    const sorted = Object.fromEntries(Object.entries(store).sort(([a], [b]) => a.localeCompare(b)));
    writeFileSync(FIXTURE, `${JSON.stringify(sorted, null, 1)}\n`);
  }
}

function keyOf(body: { method: string; params?: unknown }): string {
  if (body.method === "simulateTransaction") {
    const p = body.params as { transaction: string };
    const tx = TransactionBuilder.fromXDR(p.transaction, PASSPHRASE);
    const op = (tx as unknown as { operations: { func: xdr.HostFunction }[] }).operations[0]!;
    return `simulate:${op.func.toXDR("base64")}`;
  }
  return `${body.method}:${JSON.stringify(body.params ?? null)}`;
}

/** Serves RPC calls from the fixture (or records them). Unknown calls fail the test loudly. */
export async function useRecordedRpc(page: Page, misses: string[]): Promise<void> {
  const s = load();
  await page.route(`${RPC}/**`, async (route) => {
    const body = route.request().postDataJSON() as { id: unknown; method: string; params?: unknown };
    const key = keyOf(body);
    if (MODE === "record") {
      const res = await route.fetch();
      const json = (await res.json()) as { result?: unknown; error?: unknown };
      s[key] = json.error ? { error: json.error } : { result: json.result };
      await route.fulfill({ response: res, json });
      return;
    }
    const hit = s[key] as { result?: unknown; error?: unknown } | undefined;
    if (!hit) {
      misses.push(key.slice(0, 160));
      await route.fulfill({ status: 200, json: { jsonrpc: "2.0", id: body.id, error: { code: -32000, message: "not recorded" } } });
      return;
    }
    await route.fulfill({ status: 200, json: { jsonrpc: "2.0", id: body.id, ...hit } });
  });
}
