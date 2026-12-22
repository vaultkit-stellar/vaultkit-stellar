import { arg, Invoker, type PreparedTransaction } from "./invoker.js";

/** Everything `vault_info` returns, with camelCase keys and bigint amounts. */
export interface VaultInfo {
  asset: string;
  name: string;
  symbol: string;
  decimals: number;
  assetDecimals: number;
  offset: number;
  admin: string;
  pendingAdmin: string | null;
  manager: string;
  strategy: string | null;
  hasPendingStrategy: boolean;
  pendingStrategy: string | null;
  pendingStrategyEta: bigint;
  strategyDelay: bigint;
  minIdleBps: number;
  depositCap: bigint;
  depositsPaused: boolean;
  emergency: boolean;
  totalAssets: bigint;
  totalSupply: bigint;
  idle: bigint;
  invested: bigint;
  liquidity: bigint;
}

export interface Snapshot {
  ledger: number;
  timestamp: bigint;
  totalAssets: bigint;
  totalSupply: bigint;
}

type Raw = Record<string, unknown>;

export function toVaultInfo(r: Raw): VaultInfo {
  return {
    asset: r.asset as string,
    name: r.name as string,
    symbol: r.symbol as string,
    decimals: Number(r.decimals),
    assetDecimals: Number(r.asset_decimals),
    offset: Number(r.offset),
    admin: r.admin as string,
    pendingAdmin: (r.pending_admin as string | undefined) ?? null,
    manager: r.manager as string,
    strategy: (r.strategy as string | undefined) ?? null,
    hasPendingStrategy: Boolean(r.has_pending_strategy),
    pendingStrategy: (r.pending_strategy as string | undefined) ?? null,
    pendingStrategyEta: BigInt(r.pending_strategy_eta as bigint),
    strategyDelay: BigInt(r.strategy_delay as bigint),
    minIdleBps: Number(r.min_idle_bps),
    depositCap: BigInt(r.deposit_cap as bigint),
    depositsPaused: Boolean(r.deposits_paused),
    emergency: Boolean(r.emergency),
    totalAssets: BigInt(r.total_assets as bigint),
    totalSupply: BigInt(r.total_supply as bigint),
    idle: BigInt(r.idle as bigint),
    invested: BigInt(r.invested as bigint),
    liquidity: BigInt(r.liquidity as bigint),
  };
}

/** Parameters of a deposit or mint. */
export interface DepositArgs {
  receiver: string;
  from: string;
  operator: string;
}

/** Parameters of a withdraw or redeem. */
export interface WithdrawArgs {
  receiver: string;
  owner: string;
  operator: string;
}

/**
 * The preview moved against the user between quoting and signing by more than
 * the allowed tolerance.
 */
export class SlippageError extends Error {
  override name = "SlippageError";
  constructor(
    public readonly quoted: bigint,
    public readonly current: bigint,
  ) {
    super(`price moved: quoted ${quoted}, now ${current}`);
  }
}

/**
 * Throws `SlippageError` if `current` is worse than `quoted` by more than
 * `toleranceBps`. `higherIsBetter` is true for amounts the user receives.
 */
export function checkSlippage(quoted: bigint, current: bigint, toleranceBps: number, higherIsBetter: boolean): void {
  const slack = (quoted * BigInt(toleranceBps)) / 10_000n;
  if (higherIsBetter ? current < quoted - slack : current > quoted + slack) {
    throw new SlippageError(quoted, current);
  }
}

/** Client for any SEP-56 vault, with VaultKit extras. */
export class VaultClient {
  constructor(
    readonly invoker: Invoker,
    readonly contractId: string,
  ) {}

  private read<T>(method: string, ...args: Parameters<typeof arg.i128>[0][]): Promise<T> {
    return this.invoker.read<T>(this.contractId, method, args.map((a) => arg.i128(a)));
  }
  private readAddr<T>(method: string, address: string): Promise<T> {
    return this.invoker.read<T>(this.contractId, method, [arg.address(address)]);
  }
  private prepare<T>(source: string, method: string, args: Parameters<Invoker["prepare"]>[3]): Promise<PreparedTransaction<T>> {
    return this.invoker.prepare<T>(source, this.contractId, method, args);
  }

  // SEP-56 / SEP-41 reads
  async info(): Promise<VaultInfo> {
    return toVaultInfo(await this.invoker.read<Raw>(this.contractId, "vault_info"));
  }
  queryAsset(): Promise<string> {
    return this.invoker.read(this.contractId, "query_asset");
  }
  async totalAssets(): Promise<bigint> {
    return BigInt(await this.read<bigint>("total_assets"));
  }
  async totalSupply(): Promise<bigint> {
    return BigInt(await this.read<bigint>("total_supply"));
  }
  async decimals(): Promise<number> {
    return Number(await this.read<number>("decimals"));
  }
  name(): Promise<string> {
    return this.read("name");
  }
  symbol(): Promise<string> {
    return this.read("symbol");
  }
  async balance(account: string): Promise<bigint> {
    return BigInt(await this.readAddr<bigint>("balance", account));
  }
  async convertToShares(assets: bigint): Promise<bigint> {
    return BigInt(await this.read<bigint>("convert_to_shares", assets));
  }
  async convertToAssets(shares: bigint): Promise<bigint> {
    return BigInt(await this.read<bigint>("convert_to_assets", shares));
  }
  async previewDeposit(assets: bigint): Promise<bigint> {
    return BigInt(await this.read<bigint>("preview_deposit", assets));
  }
  async previewMint(shares: bigint): Promise<bigint> {
    return BigInt(await this.read<bigint>("preview_mint", shares));
  }
  async previewWithdraw(assets: bigint): Promise<bigint> {
    return BigInt(await this.read<bigint>("preview_withdraw", assets));
  }
  async previewRedeem(shares: bigint): Promise<bigint> {
    return BigInt(await this.read<bigint>("preview_redeem", shares));
  }
  async maxDeposit(receiver: string): Promise<bigint> {
    return BigInt(await this.readAddr<bigint>("max_deposit", receiver));
  }
  async maxMint(receiver: string): Promise<bigint> {
    return BigInt(await this.readAddr<bigint>("max_mint", receiver));
  }
  async maxWithdraw(owner: string): Promise<bigint> {
    return BigInt(await this.readAddr<bigint>("max_withdraw", owner));
  }
  async maxRedeem(owner: string): Promise<bigint> {
    return BigInt(await this.readAddr<bigint>("max_redeem", owner));
  }

  // VaultKit reads
  async snapshots(start = 0, limit = 256): Promise<Snapshot[]> {
    const raw = await this.invoker.read<Raw[]>(this.contractId, "snapshots", [arg.u32(start), arg.u32(limit)]);
    return raw.map((s) => ({
      ledger: Number(s.ledger),
      timestamp: BigInt(s.timestamp as bigint),
      totalAssets: BigInt(s.total_assets as bigint),
      totalSupply: BigInt(s.total_supply as bigint),
    }));
  }

  // SEP-56 writes
  prepareDeposit(assets: bigint, a: DepositArgs) {
    return this.prepare<bigint>(a.operator, "deposit", [arg.i128(assets), arg.address(a.receiver), arg.address(a.from), arg.address(a.operator)]);
  }
  prepareMint(shares: bigint, a: DepositArgs) {
    return this.prepare<bigint>(a.operator, "mint", [arg.i128(shares), arg.address(a.receiver), arg.address(a.from), arg.address(a.operator)]);
  }
  prepareWithdraw(assets: bigint, a: WithdrawArgs) {
    return this.prepare<bigint>(a.operator, "withdraw", [arg.i128(assets), arg.address(a.receiver), arg.address(a.owner), arg.address(a.operator)]);
  }
  prepareRedeem(shares: bigint, a: WithdrawArgs) {
    return this.prepare<bigint>(a.operator, "redeem", [arg.i128(shares), arg.address(a.receiver), arg.address(a.owner), arg.address(a.operator)]);
  }

  // VaultKit management writes (source = admin or manager)
  prepareInvest(manager: string, amount: bigint) {
    return this.prepare<void>(manager, "invest", [arg.i128(amount)]);
  }
  prepareDivest(manager: string, amount: bigint) {
    return this.prepare<void>(manager, "divest", [arg.i128(amount)]);
  }
  prepareSync(source: string) {
    return this.prepare<bigint>(source, "sync", []);
  }
  prepareEmergencyExit(admin: string) {
    return this.prepare<void>(admin, "emergency_exit", []);
  }
  prepareEndEmergency(admin: string) {
    return this.prepare<void>(admin, "end_emergency", []);
  }
  prepareProposeStrategy(admin: string, strategy: string | null) {
    return this.prepare<bigint>(admin, "propose_strategy", [arg.optionAddress(strategy)]);
  }
  prepareAcceptStrategy(admin: string) {
    return this.prepare<void>(admin, "accept_strategy", []);
  }
  prepareCancelStrategy(admin: string) {
    return this.prepare<void>(admin, "cancel_strategy", []);
  }
  prepareSetDepositCap(admin: string, cap: bigint) {
    return this.prepare<void>(admin, "set_deposit_cap", [arg.i128(cap)]);
  }
  preparePauseDeposits(admin: string, paused: boolean) {
    return this.prepare<void>(admin, "pause_deposits", [arg.bool(paused)]);
  }
  prepareSetManager(admin: string, manager: string) {
    return this.prepare<void>(admin, "set_manager", [arg.address(manager)]);
  }
  prepareSetMinIdleBps(admin: string, bps: number) {
    return this.prepare<void>(admin, "set_min_idle_bps", [arg.u32(bps)]);
  }
  prepareSetStrategyDelay(admin: string, seconds: bigint) {
    return this.prepare<void>(admin, "set_strategy_delay", [arg.u64(seconds)]);
  }
}
