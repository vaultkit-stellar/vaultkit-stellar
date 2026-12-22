import { Address, Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import { describe, expect, it } from "vitest";
import { cursorLedger, decodeEvent } from "../src/events.js";

const meta = { id: "1", contractId: "C", ledger: 10, ledgerClosedAt: "", txHash: "h" };
const sym = (s: string) => xdr.ScVal.scvSymbol(s);
const addr = () => Keypair.random().publicKey();
const map = (o: Record<string, xdr.ScVal>) =>
  xdr.ScVal.scvMap(Object.entries(o).map(([k, v]) => new xdr.ScMapEntry({ key: sym(k), val: v })));
const i128 = (v: bigint) => nativeToScVal(v, { type: "i128" });

describe("decodeEvent", () => {
  it("decodes SEP-56 deposit with topics in standard order", () => {
    const [op, from, rcv] = [addr(), addr(), addr()];
    const e = decodeEvent(
      meta,
      [sym("deposit"), new Address(op).toScVal(), new Address(from).toScVal(), new Address(rcv).toScVal()],
      map({ assets: i128(100n), shares: i128(100_000n) }),
    );
    expect(e).toMatchObject({ type: "deposit", operator: op, from, receiver: rcv, assets: 100n, shares: 100_000n });
  });

  it("decodes withdraw", () => {
    const [op, rcv, owner] = [addr(), addr(), addr()];
    const e = decodeEvent(
      meta,
      [sym("withdraw"), new Address(op).toScVal(), new Address(rcv).toScVal(), new Address(owner).toScVal()],
      map({ assets: i128(5n), shares: i128(4n) }),
    );
    expect(e).toMatchObject({ type: "withdraw", operator: op, receiver: rcv, owner, assets: 5n, shares: 4n });
  });

  it("decodes synced gain and loss", () => {
    const e = decodeEvent(meta, [sym("synced")], map({ gain: i128(7n), loss: i128(0n), total_assets: i128(107n), total_supply: i128(100n) }));
    expect(e).toMatchObject({ type: "synced", gain: 7n, loss: 0n, totalAssets: 107n, totalSupply: 100n });
  });

  it("decodes strategy removal proposals as null", () => {
    const e = decodeEvent(meta, [sym("strategy_proposed")], map({ eta: nativeToScVal(99n, { type: "u64" }), strategy: xdr.ScVal.scvVoid() }));
    expect(e).toMatchObject({ type: "strategy_proposed", strategy: null, eta: 99n });
  });

  it("keeps unknown events instead of dropping them", () => {
    const e = decodeEvent(meta, [sym("transfer")], i128(3n));
    expect(e.type).toBe("unknown");
  });
});

describe("cursorLedger", () => {
  it("reads the ledger from a TOID cursor", () => {
    expect(cursorLedger(`${(6379158n << 32n).toString()}-0000000000`)).toBe(6379158);
    expect(cursorLedger("0026933112847990783-4294967295")).toBe(Number(26933112847990783n >> 32n));
  });
});
