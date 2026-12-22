import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { scValToNative, type xdr } from "@stellar/stellar-sdk";
import { describe, expect, it } from "vitest";
import { runChecks } from "../src/checker.js";
import { SimulationError, type Invoker } from "../src/invoker.js";
import { TESTNET } from "../src/network.js";

// Built by `stellar contract build` at the repository root.
const wasmDir = fileURLToPath(new URL("../../../target/wasm32v1-none/release/", import.meta.url));
function wasm(name: string): Buffer {
  const path = `${wasmDir}${name}.wasm`;
  if (!existsSync(path)) throw new Error(`${path} is missing: run \`stellar contract build\` at the repository root first`);
  return readFileSync(path);
}

const VAULT = "CDOK5HV3JPLJKUWOAW6LCTQKI2U6Z4QRWXVA6ZJ57AXEV3IBVV4RC6ZX";
const ASSET = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";

interface Model {
  supply: bigint;
  assets: bigint;
  offset: number;
  roundDepositUp?: boolean;
  zeroNotZero?: boolean;
}

/** A fake RPC whose simulations follow VaultKit's maths. */
function fakeInvoker(code: Buffer, m: Model): Invoker {
  const v = 10n ** BigInt(m.offset);
  const div = (a: bigint, b: bigint, up: boolean) => (up ? (a + b - 1n) / b : a / b);
  const toShares = (x: bigint, up: boolean) => div(x * (m.supply + v), m.assets + 1n, up);
  const toAssets = (x: bigint, up: boolean) => div(x * (m.assets + 1n), m.supply + v, up);
  const read = async (id: string, method: string, args: xdr.ScVal[] = []) => {
    const a = args.map((x) => scValToNative(x) as unknown);
    const n = a[0] as bigint;
    if (id === ASSET) {
      if (method === "decimals") return 7;
      if (method === "balance") return m.assets;
    }
    if (typeof n === "bigint" && n < 0n) throw new SimulationError(method, "Error(Contract, #1015)");
    if (m.zeroNotZero && n === 0n) return 1n;
    switch (method) {
      case "query_asset": return ASSET;
      case "total_assets": return m.assets;
      case "total_supply": return m.supply;
      case "decimals": return 7 + m.offset;
      case "convert_to_shares": return toShares(n, false);
      case "convert_to_assets": return toAssets(n, false);
      case "preview_deposit": return toShares(n, Boolean(m.roundDepositUp));
      case "preview_mint": return toAssets(n, true);
      case "preview_withdraw": return toShares(n, true);
      case "preview_redeem": return toAssets(n, false);
      case "max_withdraw":
      case "max_redeem": return 0n;
      case "max_deposit":
      case "max_mint": return (1n << 127n) - 1n;
      default: throw new SimulationError(method, "HostError: Error(WasmVm, MissingValue)");
    }
  };
  return {
    network: TESTNET,
    read,
    server: {
      getLatestLedger: async () => ({ sequence: 100 }),
      getContractWasmByContractId: async () => code,
    },
  } as unknown as Invoker;
}

const failures = (r: Awaited<ReturnType<typeof runChecks>>) => r.items.filter((i) => i.status === "fail").map((i) => i.id);

describe("runChecks", () => {
  it("passes VaultKit's vault interface", async () => {
    const r = await runChecks(fakeInvoker(wasm("vaultkit_vault"), { supply: 1_000_000n, assets: 1_000n, offset: 3 }), VAULT);
    expect(failures(r)).toEqual([]);
    expect(r.summary.pass).toBeGreaterThan(30);
    expect(r.disclaimer).toMatch(/not a security audit/);
  });

  it("passes OpenZeppelin's example vault interface", async () => {
    const r = await runChecks(fakeInvoker(wasm("oz_reference_vault"), { supply: 0n, assets: 0n, offset: 0 }), VAULT);
    expect(failures(r)).toEqual([]);
  });

  it("flags a contract that is not a vault", async () => {
    const r = await runChecks(fakeInvoker(wasm("vaultkit_strategy_stream"), { supply: 0n, assets: 0n, offset: 0 }), VAULT);
    expect(failures(r)).toContain("fn:deposit");
    expect(failures(r)).toContain("sep41");
  });

  it("catches deposits that round in the depositor's favour", async () => {
    const r = await runChecks(fakeInvoker(wasm("vaultkit_vault"), { supply: 3_333_333n, assets: 1_000_000n, offset: 0, roundDepositUp: true }), VAULT);
    expect(failures(r)).toContain("rounding");
  });

  it("catches non-zero results for zero inputs", async () => {
    const r = await runChecks(fakeInvoker(wasm("vaultkit_vault"), { supply: 10n, assets: 10n, offset: 0, zeroNotZero: true }), VAULT);
    expect(failures(r)).toContain("zero:preview_deposit");
  });

  it("rejects an account address without touching the network", async () => {
    const r = await runChecks({ network: TESTNET } as unknown as Invoker, "GCGUHCEN2XY7EEJHPSXYNXV6VGPU2KRNBDSD2XFFRNFNVBHWKSTFLMIK");
    expect(failures(r)).toEqual(["address"]);
  });
});

describe("EMPTY_ACCOUNT", () => {
  it("is derived from the documented fixed seed", async () => {
    const { Keypair } = await import("@stellar/stellar-sdk");
    const { EMPTY_ACCOUNT } = await import("../src/checker.js");
    expect(Keypair.fromRawEd25519Seed(Buffer.alloc(32, 0x56)).publicKey()).toBe(EMPTY_ACCOUNT);
  });
});
