import { arg, Invoker } from "./invoker.js";

/** Creation-time record of a vault, as stored by the factory. */
export interface VaultRecord {
  index: number;
  address: string;
  asset: string;
  admin: string;
  strategy: string | null;
  name: string;
  symbol: string;
  offset: number;
  createdAt: bigint;
  createdLedger: number;
}

export interface CreateVaultArgs {
  admin: string;
  asset: string;
  name: string;
  symbol: string;
  offset: number;
  depositCap: bigint;
  /** Deploys a stream strategy with this sponsor when set. */
  streamSponsor: string | null;
}

type Raw = Record<string, unknown>;

export function toVaultRecord(r: Raw): VaultRecord {
  return {
    index: Number(r.index),
    address: r.address as string,
    asset: r.asset as string,
    admin: r.admin as string,
    strategy: (r.strategy as string | undefined) ?? null,
    name: r.name as string,
    symbol: r.symbol as string,
    offset: Number(r.offset),
    createdAt: BigInt(r.created_at as bigint),
    createdLedger: Number(r.created_ledger),
  };
}

export const MAX_PAGE = 50;

export class FactoryClient {
  constructor(
    readonly invoker: Invoker,
    readonly contractId: string,
  ) {}

  async vaultCount(): Promise<number> {
    return Number(await this.invoker.read<number>(this.contractId, "vault_count"));
  }

  async listVaults(start = 0, limit = MAX_PAGE): Promise<VaultRecord[]> {
    const raw = await this.invoker.read<Raw[]>(this.contractId, "list_vaults", [arg.u32(start), arg.u32(limit)]);
    return raw.map(toVaultRecord);
  }

  /** Every vault, fetched page by page. */
  async allVaults(): Promise<VaultRecord[]> {
    const count = await this.vaultCount();
    const out: VaultRecord[] = [];
    for (let start = 0; start < count; start += MAX_PAGE) {
      out.push(...(await this.listVaults(start, MAX_PAGE)));
    }
    return out;
  }

  async getVault(index: number): Promise<VaultRecord | null> {
    const r = await this.invoker.read<Raw | null>(this.contractId, "get_vault", [arg.u32(index)]);
    return r ? toVaultRecord(r) : null;
  }

  async prepareCreateVault(a: CreateVaultArgs) {
    const prepared = await this.invoker.prepare<Raw>(a.admin, this.contractId, "create_vault", [
      arg.address(a.admin),
      arg.address(a.asset),
      arg.string(a.name),
      arg.string(a.symbol),
      arg.u32(a.offset),
      arg.i128(a.depositCap),
      arg.optionAddress(a.streamSponsor),
    ]);
    return { ...prepared, result: toVaultRecord(prepared.result) };
  }
}
