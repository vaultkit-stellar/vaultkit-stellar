/**
 * Read-only checks on a deployed vault. Everything here is a simulation: no
 * transaction is ever built for signing, so running a check can never move
 * funds. The results are evidence of conformance, not an audit.
 */
import { contract, xdr } from "@stellar/stellar-sdk";
import { arg, Invoker, isContractAddress, SimulationError } from "./invoker.js";
import { toVaultInfo, type VaultInfo } from "./vault.js";

export type CheckStatus = "pass" | "fail" | "warn" | "info";

export interface CheckItem {
  id: string;
  group: "interface" | "events" | "consistency" | "rounding" | "vaultkit";
  title: string;
  status: CheckStatus;
  detail: string;
}

export interface CheckReport {
  vault: string;
  network: string;
  checkedAt: string;
  latestLedger: number;
  items: CheckItem[];
  summary: Record<CheckStatus, number>;
  /** Present when the vault exposes VaultKit's `vault_info`. */
  vaultKit: VaultInfo | null;
  disclaimer: string;
}

export const DISCLAIMER =
  "These read-only checks compare a deployed vault with the SEP-56 standard using simulations. They are not a security audit.";

/** SEP-56 functions with their parameter names and types. */
export const SEP56_FUNCTIONS: Record<string, [string, string][]> = {
  total_supply: [],
  query_asset: [],
  total_assets: [],
  convert_to_shares: [["assets", "i128"]],
  convert_to_assets: [["shares", "i128"]],
  max_deposit: [["receiver", "address"]],
  preview_deposit: [["assets", "i128"]],
  deposit: [["assets", "i128"], ["receiver", "address"], ["from", "address"], ["operator", "address"]],
  max_mint: [["receiver", "address"]],
  preview_mint: [["shares", "i128"]],
  mint: [["shares", "i128"], ["receiver", "address"], ["from", "address"], ["operator", "address"]],
  max_withdraw: [["owner", "address"]],
  preview_withdraw: [["assets", "i128"]],
  withdraw: [["assets", "i128"], ["receiver", "address"], ["owner", "address"], ["operator", "address"]],
  max_redeem: [["owner", "address"]],
  preview_redeem: [["shares", "i128"]],
  redeem: [["shares", "i128"], ["receiver", "address"], ["owner", "address"], ["operator", "address"]],
};

export const SEP41_FUNCTIONS = ["allowance", "approve", "balance", "transfer", "transfer_from", "burn", "burn_from", "decimals", "name", "symbol"];

const SEP56_EVENTS: Record<string, string[]> = {
  deposit: ["operator", "from", "receiver"],
  withdraw: ["operator", "receiver", "owner"],
};

function typeName(t: xdr.ScSpecTypeDef): string {
  return t.type.replace(/^scSpecType/, "").toLowerCase();
}

/**
 * Account used to check that an empty holder can withdraw nothing. Derived from
 * a public, fixed seed, so it is reproducible; it holds no shares.
 */
export const EMPTY_ACCOUNT = "GCEN6VLECNJYWABACXUWDGYBXW24YSGHEFLEK6JFMP2UMD3TA6TWGC7U"; // Keypair.fromRawEd25519Seed(Buffer.alloc(32, 0x56))

/** Amounts used for the rounding relations. */
const PROBES = [1n, 7n, 1_001n, 10_000_003n, 10_000_000_007n, 1_000_000_000_000n];

export async function runChecks(invoker: Invoker, vault: string): Promise<CheckReport> {
  const items: CheckItem[] = [];
  const add = (group: CheckItem["group"], id: string, title: string, status: CheckStatus, detail = "") =>
    items.push({ id, group, title, status, detail });

  const report = (vaultKit: VaultInfo | null, latestLedger: number): CheckReport => {
    const summary = { pass: 0, fail: 0, warn: 0, info: 0 };
    for (const i of items) summary[i.status]++;
    return {
      vault,
      network: invoker.network.name,
      checkedAt: new Date().toISOString(),
      latestLedger,
      items,
      summary,
      vaultKit,
      disclaimer: DISCLAIMER,
    };
  };

  if (!isContractAddress(vault)) {
    add("interface", "address", "Vault address", "fail", "Not a contract (C...) address.");
    return report(null, 0);
  }
  const latest = (await invoker.server.getLatestLedger()).sequence;

  // ------------------------------------------------------------ interface
  let spec: contract.Spec | null = null;
  try {
    spec = contract.Spec.fromWasm(await invoker.server.getContractWasmByContractId(vault));
  } catch (e) {
    add("interface", "spec", "Contract interface", "fail", `Could not read the contract's code or interface: ${(e as Error).message}`);
  }
  if (spec) {
    const funcs = new Map(spec.funcs().map((f) => [f.name.toString(), f]));
    for (const [name, params] of Object.entries(SEP56_FUNCTIONS)) {
      const f = funcs.get(name);
      if (!f) {
        add("interface", `fn:${name}`, `SEP-56 ${name}`, "fail", "Function is missing.");
        continue;
      }
      const got = f.inputs.map((i) => [i.name.toString(), typeName(i.type)] as [string, string]);
      const ok = got.length === params.length && got.every(([n, t], i) => n === params[i]?.[0] && t === params[i]?.[1]);
      add(
        "interface",
        `fn:${name}`,
        `SEP-56 ${name}`,
        ok ? "pass" : "fail",
        ok ? "" : `Expected (${params.map((p) => p.join(": ")).join(", ")}), found (${got.map((p) => p.join(": ")).join(", ")}).`,
      );
    }
    const missing41 = SEP41_FUNCTIONS.filter((n) => !funcs.has(n));
    const required41 = missing41.filter((n) => n !== "burn" && n !== "burn_from");
    add(
      "interface",
      "sep41",
      "SEP-41 share token functions",
      required41.length ? "fail" : missing41.length ? "warn" : "pass",
      missing41.length ? `Missing: ${missing41.join(", ")}.` : "",
    );

    const events = spec.events();
    for (const [name, topics] of Object.entries(SEP56_EVENTS)) {
      const ev = events.find((e) => e.name.toString().toLowerCase() === name);
      if (!ev) {
        add("events", `event:${name}`, `${name} event declared`, "warn", "The contract does not declare this event in its interface; it may still emit it.");
        continue;
      }
      const params = ev.params;
      const topicNames = params.filter((p) => p.location.name === "scSpecEventParamLocationTopicList").map((p) => p.name.toString());
      const dataNames = params.filter((p) => p.location.name !== "scSpecEventParamLocationTopicList").map((p) => p.name.toString());
      const ok = topicNames.join(",") === topics.join(",") && dataNames.includes("assets") && dataNames.includes("shares");
      add(
        "events",
        `event:${name}`,
        `${name} event topics`,
        ok ? "pass" : "fail",
        ok ? "" : `Expected topics (${topics.join(", ")}) and data (assets, shares); found topics (${topicNames.join(", ")}) and data (${dataNames.join(", ")}).`,
      );
    }
  }

  // ------------------------------------------------------------ consistency
  const read = async <T>(method: string, args: xdr.ScVal[] = []): Promise<T | SimulationError> => {
    try {
      return await invoker.read<T>(vault, method, args);
    } catch (e) {
      if (e instanceof SimulationError) return e;
      throw e;
    }
  };
  const isErr = (v: unknown): v is SimulationError => v instanceof SimulationError;
  const num = async (method: string, args: xdr.ScVal[] = []): Promise<bigint | SimulationError> => {
    const r = await read<bigint>(method, args);
    return isErr(r) ? r : BigInt(r);
  };

  const asset = await read<string>("query_asset");
  const totalAssets = await num("total_assets");
  const totalSupply = await num("total_supply");
  const decimals = await read<number>("decimals");

  if (isErr(asset)) add("consistency", "asset", "query_asset", "fail", asset.detail);
  else add("consistency", "asset", "query_asset", "pass", asset);

  if (isErr(totalAssets) || isErr(totalSupply)) {
    add("consistency", "totals", "Totals readable", "fail", "total_assets or total_supply failed in simulation.");
    return report(null, latest);
  }
  add("consistency", "totals", "Totals are not negative", totalAssets >= 0n && totalSupply >= 0n ? "pass" : "fail", `total_assets ${totalAssets}, total_supply ${totalSupply}`);
  if (totalSupply === 0n && totalAssets > 0n) {
    add("consistency", "empty-with-assets", "Assets without shares", "warn", "The vault holds assets but has no shares; the next depositor's shares are priced against them.");
  }

  if (!isErr(asset) && !isErr(decimals)) {
    try {
      const assetDecimals = Number(await invoker.read<number>(asset, "decimals"));
      const offset = Number(decimals) - assetDecimals;
      add(
        "consistency",
        "decimals",
        "Share decimals",
        offset >= 0 ? "pass" : "fail",
        `Shares ${decimals} decimals, asset ${assetDecimals}${offset >= 0 ? ` (offset ${offset})` : ""}.`,
      );
      if (offset === 0) {
        add("consistency", "offset", "Decimals offset", "info", "Offset 0: a donation attack is unprofitable but cheaper to attempt than with a larger offset.");
      }
      const unit = 10n ** BigInt(decimals);
      const price = await num("convert_to_assets", [arg.i128(unit)]);
      if (!isErr(price)) {
        add("consistency", "price", "Share price", "info", `1 share = ${price} smallest asset units (${assetDecimals} decimals).`);
      }
      const held = BigInt(await invoker.read<bigint>(asset, "balance", [arg.address(vault)]));
      add("consistency", "held", "Asset held by the vault contract", "info", `${held} of ${totalAssets} reported total assets.`);
    } catch (e) {
      add("consistency", "decimals", "Asset readable", "warn", `Could not read the asset: ${(e as Error).message}`);
    }
  }

  // Zero and negative inputs.
  for (const m of ["convert_to_shares", "convert_to_assets", "preview_deposit", "preview_mint", "preview_withdraw", "preview_redeem"]) {
    const zero = await num(m, [arg.i128(0n)]);
    add("consistency", `zero:${m}`, `${m}(0) is 0`, !isErr(zero) && zero === 0n ? "pass" : "fail", isErr(zero) ? zero.detail : `returned ${zero}`);
    const negative = await num(m, [arg.i128(-1n)]);
    add("consistency", `neg:${m}`, `${m}(-1) is rejected`, isErr(negative) ? "pass" : "fail", isErr(negative) ? "" : `returned ${negative}`);
  }

  // An address nobody controls owns nothing. Fixed, so results are reproducible.
  const stranger = EMPTY_ACCOUNT;
  const mw = await num("max_withdraw", [arg.address(stranger)]);
  const mr = await num("max_redeem", [arg.address(stranger)]);
  add("consistency", "max-empty", "max_withdraw and max_redeem are 0 for an empty account", mw === 0n && mr === 0n ? "pass" : "fail", `max_withdraw ${isErr(mw) ? mw.detail : mw}, max_redeem ${isErr(mr) ? mr.detail : mr}`);
  const md = await num("max_deposit", [arg.address(stranger)]);
  const mm = await num("max_mint", [arg.address(stranger)]);
  add("consistency", "max-deposit", "max_deposit and max_mint are not negative", !isErr(md) && !isErr(mm) && md >= 0n && mm >= 0n ? "pass" : "fail", `max_deposit ${isErr(md) ? md.detail : md}, max_mint ${isErr(mm) ? mm.detail : mm}`);
  if (md === 0n) add("consistency", "deposits-open", "Deposits open", "info", "max_deposit is 0: deposits are paused or the cap is reached.");

  // ------------------------------------------------------------ rounding
  const problems: string[] = [];
  for (const x of PROBES) {
    const [pd, pw, cs, pr, pm, ca] = await Promise.all([
      num("preview_deposit", [arg.i128(x)]),
      num("preview_withdraw", [arg.i128(x)]),
      num("convert_to_shares", [arg.i128(x)]),
      num("preview_redeem", [arg.i128(x)]),
      num("preview_mint", [arg.i128(x)]),
      num("convert_to_assets", [arg.i128(x)]),
    ]);
    if ([pd, pw, cs, pr, pm, ca].some(isErr)) {
      problems.push(`previews for ${x} failed in simulation`);
      continue;
    }
    const [d, w, c, r, m, a] = [pd, pw, cs, pr, pm, ca] as bigint[];
    if (d! > c!) problems.push(`preview_deposit(${x}) = ${d} > convert_to_shares = ${c}`);
    if (w! < c!) problems.push(`preview_withdraw(${x}) = ${w} < convert_to_shares = ${c}`);
    if (r! > a!) problems.push(`preview_redeem(${x}) = ${r} > convert_to_assets = ${a}`);
    if (m! < a!) problems.push(`preview_mint(${x}) = ${m} < convert_to_assets = ${a}`);
    const back = await num("preview_redeem", [arg.i128(d!)]);
    if (!isErr(back) && back > x) problems.push(`depositing ${x} then redeeming would return ${back}`);
  }
  add("rounding", "rounding", "Rounding favours the vault", problems.length ? "fail" : "pass", problems.join("; ") || `Checked ${PROBES.length} amounts.`);

  // ------------------------------------------------------------ VaultKit extras
  let vaultKit: VaultInfo | null = null;
  const rawInfo = await read<Record<string, unknown>>("vault_info");
  if (!isErr(rawInfo)) {
    vaultKit = toVaultInfo(rawInfo);
    const v = vaultKit;
    add("vaultkit", "detected", "VaultKit vault", "info", "Exposes vault_info; extra checks below.");
    add("vaultkit", "accounting", "idle + invested = total_assets", v.idle + v.invested === v.totalAssets ? "pass" : "fail", `idle ${v.idle}, invested ${v.invested}, total ${v.totalAssets}`);
    add("vaultkit", "liquidity", "Liquidity", v.liquidity >= v.totalAssets ? "pass" : "warn", v.liquidity >= v.totalAssets ? "Every asset can be withdrawn now." : `Only ${v.liquidity} of ${v.totalAssets} can be withdrawn now; max_withdraw reports the lower number.`);
    add("vaultkit", "admin", "Admin powers", "info", `Admin ${v.admin} can propose strategies (after a ${v.strategyDelay}s delay), pause deposits, set the cap, and trigger an emergency exit. Withdrawals cannot be paused. Manager ${v.manager} can invest and divest.`);
    if (v.hasPendingStrategy) {
      add("vaultkit", "pending", "Pending strategy change", "warn", `${v.pendingStrategy ?? "removal of the strategy"} can be accepted from ${new Date(Number(v.pendingStrategyEta) * 1000).toISOString()}.`);
    }
    if (v.emergency) add("vaultkit", "emergency", "Emergency mode", "warn", "Deposits and investing are blocked; withdrawals are open.");
    else if (v.depositsPaused) add("vaultkit", "paused", "Deposits paused", "info", "Withdrawals remain open.");
    if (v.strategy) {
      const strategy = v.strategy;
      try {
        const sAsset = await invoker.read<string>(strategy, "asset");
        // Two simulations can land on different ledgers while a strategy accrues,
        // so read both together and retry once before calling a difference real.
        const readPair = () =>
          Promise.all([
            invoker.read<bigint>(vault, "invested_assets").then(BigInt),
            invoker.read<bigint>(strategy, "total_value", [arg.address(vault)]).then(BigInt),
          ]);
        let [invested, value] = await readPair();
        if (invested !== value) [invested, value] = await readPair();
        if (sAsset !== v.asset) {
          add("vaultkit", "strategy", "Strategy matches the vault", "fail", `strategy ${strategy} holds ${sAsset}, the vault holds ${v.asset}`);
        } else if (invested === value) {
          add("vaultkit", "strategy", "Strategy matches the vault", "pass", `strategy ${strategy}: same asset, value ${value}`);
        } else {
          add("vaultkit", "strategy", "Strategy matches the vault", "warn", `same asset; the vault reports ${invested} invested and the strategy ${value}. Reads may have landed on different ledgers.`);
        }
      } catch (e) {
        add("vaultkit", "strategy", "Strategy readable", "fail", (e as Error).message);
      }
    }
  }

  return report(vaultKit, latest);
}
