import { arg, Invoker } from "./invoker.js";

/** Stream strategy state. The yield is funded by a sponsor. */
export interface StreamInfo {
  vault: string;
  asset: string;
  sponsor: string;
  stream: { amount: bigint; start: bigint; end: bigint };
  unreleased: bigint;
  ratePerSecond: bigint;
  principal: bigint;
  totalFunded: bigint;
  totalValue: bigint;
}

type Raw = Record<string, unknown>;

export class StreamClient {
  constructor(
    readonly invoker: Invoker,
    readonly contractId: string,
  ) {}

  async info(): Promise<StreamInfo> {
    const r = await this.invoker.read<Raw>(this.contractId, "info");
    const s = r.stream as Raw;
    return {
      vault: r.vault as string,
      asset: r.asset as string,
      sponsor: r.sponsor as string,
      stream: { amount: BigInt(s.amount as bigint), start: BigInt(s.start as bigint), end: BigInt(s.end as bigint) },
      unreleased: BigInt(r.unreleased as bigint),
      ratePerSecond: BigInt(r.rate_per_second as bigint),
      principal: BigInt(r.principal as bigint),
      totalFunded: BigInt(r.total_funded as bigint),
      totalValue: BigInt(r.total_value as bigint),
    };
  }

  /** Strategy interface: value attributable to `vault`. */
  async totalValue(vault: string): Promise<bigint> {
    return BigInt(await this.invoker.read<bigint>(this.contractId, "total_value", [arg.address(vault)]));
  }

  asset(): Promise<string> {
    return this.invoker.read(this.contractId, "asset");
  }

  /** Sponsor funds `amount`, released evenly until `end` (unix seconds). */
  prepareFund(sponsor: string, amount: bigint, end: bigint) {
    return this.invoker.prepare<void>(sponsor, this.contractId, "fund", [arg.i128(amount), arg.u64(end)]);
  }
}
