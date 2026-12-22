import {
  Account,
  Address,
  BASE_FEE,
  Contract,
  Keypair,
  Operation,
  StrKey,
  TransactionBuilder,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from "@stellar/stellar-sdk";
import { TESTNET, type NetworkConfig } from "./network.js";

/** A contract call failed in simulation. `message` holds the host error. */
export class SimulationError extends Error {
  override name = "SimulationError";
  constructor(
    public readonly method: string,
    public readonly detail: string,
  ) {
    super(`${method} failed: ${detail}`);
  }

  /** Contract error code, e.g. 405 for ExceededMaxDeposit, if present. */
  get contractErrorCode(): number | undefined {
    const m = /Error\(Contract, #(\d+)\)/.exec(this.detail);
    return m?.[1] ? Number(m[1]) : undefined;
  }
}

/** Part of the contract's storage has expired and must be restored first. */
export class RestoreRequiredError extends Error {
  override name = "RestoreRequiredError";
  constructor(public readonly restoreXdr: string) {
    super("Some contract storage has expired. Sign the restore transaction first, then retry.");
  }
}

/** A submitted transaction failed. */
export class TransactionFailedError extends Error {
  override name = "TransactionFailedError";
  constructor(
    public readonly hash: string,
    detail: string,
  ) {
    super(`transaction ${hash} failed: ${detail}`);
  }
}

/** A transaction ready for a wallet to sign. */
export interface PreparedTransaction<T> {
  /** Base64 transaction envelope, simulated and assembled. */
  xdr: string;
  /** The value the call returns, as simulated now. */
  result: T;
  /** Total fee in stroops. */
  fee: string;
}

export interface SubmitResult<T> {
  hash: string;
  result: T;
  ledger: number;
}

// Argument helpers -----------------------------------------------------------

export const arg = {
  i128: (v: bigint) => nativeToScVal(v, { type: "i128" }),
  u32: (v: number) => nativeToScVal(v, { type: "u32" }),
  u64: (v: bigint | number) => nativeToScVal(BigInt(v), { type: "u64" }),
  bool: (v: boolean) => xdr.ScVal.scvBool(v),
  string: (v: string) => nativeToScVal(v, { type: "string" }),
  address: (v: string) => new Address(v).toScVal(),
  optionAddress: (v: string | null | undefined) => (v ? new Address(v).toScVal() : xdr.ScVal.scvVoid()),
};

/** True when `value` is a valid G, C, M or (testnet) contract address. */
export function isValidAddress(value: string): boolean {
  try {
    Address.fromString(value.trim());
    return true;
  } catch {
    return StrKey.isValidMed25519PublicKey(value.trim());
  }
}

export function isContractAddress(value: string): boolean {
  return StrKey.isValidContract(value.trim());
}

/**
 * Low-level contract access over RPC. Reads are simulations and never need a
 * signature. Writes are prepared for a wallet to sign, then submitted.
 */
export class Invoker {
  readonly server: rpc.Server;
  readonly network: NetworkConfig;
  /** Account used as the source of read-only simulations. Never signs. */
  readonly readSource: string;

  constructor(network: NetworkConfig = TESTNET, server?: rpc.Server) {
    this.network = network;
    this.server = server ?? new rpc.Server(network.rpcUrl);
    this.readSource = Keypair.random().publicKey();
  }

  private build(source: Account, contractId: string, method: string, args: xdr.ScVal[]) {
    return new TransactionBuilder(source, {
      fee: BASE_FEE,
      networkPassphrase: this.network.networkPassphrase,
    })
      .addOperation(new Contract(contractId).call(method, ...args))
      .setTimeout(300)
      .build();
  }

  /** Simulates a call and returns the raw return value. */
  async simulateRaw(contractId: string, method: string, args: xdr.ScVal[] = []): Promise<xdr.ScVal> {
    const tx = this.build(new Account(this.readSource, "0"), contractId, method, args);
    const sim = await this.server.simulateTransaction(tx);
    if (rpc.Api.isSimulationError(sim)) {
      throw new SimulationError(method, sim.error);
    }
    if (!sim.result) {
      throw new SimulationError(method, "no result returned");
    }
    return sim.result.retval;
  }

  /** Simulates a read-only call and converts the result to JavaScript. */
  async read<T>(contractId: string, method: string, args: xdr.ScVal[] = []): Promise<T> {
    return scValToNative(await this.simulateRaw(contractId, method, args)) as T;
  }

  /**
   * Builds, simulates and assembles a call with `source` as the transaction
   * source (and usually the signer). Returns the envelope to sign and the
   * value the call is expected to return.
   */
  async prepare<T>(source: string, contractId: string, method: string, args: xdr.ScVal[]): Promise<PreparedTransaction<T>> {
    const account = await this.server.getAccount(source);
    const tx = this.build(account, contractId, method, args);
    const sim = await this.server.simulateTransaction(tx);
    if (rpc.Api.isSimulationError(sim)) {
      throw new SimulationError(method, sim.error);
    }
    if (rpc.Api.isSimulationRestore(sim)) {
      throw new RestoreRequiredError(await this.restoreTransaction(source, sim));
    }
    const assembled = rpc.assembleTransaction(tx, sim).build();
    return {
      xdr: assembled.toXDR(),
      result: (sim.result ? scValToNative(sim.result.retval) : undefined) as T,
      fee: assembled.fee,
    };
  }

  private async restoreTransaction(source: string, sim: rpc.Api.SimulateTransactionRestoreResponse): Promise<string> {
    const account = await this.server.getAccount(source);
    const fee = (BigInt(BASE_FEE) + BigInt(sim.restorePreamble.minResourceFee)).toString();
    return new TransactionBuilder(account, { fee, networkPassphrase: this.network.networkPassphrase })
      .setSorobanData(sim.restorePreamble.transactionData.build())
      .addOperation(Operation.restoreFootprint({}))
      .setTimeout(300)
      .build()
      .toXDR();
  }

  /** Submits a signed envelope and waits for the result. */
  async submit<T = unknown>(signedXdr: string): Promise<SubmitResult<T>> {
    const tx = TransactionBuilder.fromXDR(signedXdr, this.network.networkPassphrase);
    const sent = await this.server.sendTransaction(tx);
    if (sent.status === "ERROR") {
      throw new TransactionFailedError(sent.hash, sent.errorResult?.result.type ?? "rejected");
    }
    const res = await this.server.pollTransaction(sent.hash, { attempts: 60, sleepStrategy: () => 1000 });
    if (res.status === "SUCCESS") {
      return {
        hash: sent.hash,
        result: (res.returnValue ? scValToNative(res.returnValue) : undefined) as T,
        ledger: res.ledger,
      };
    }
    if (res.status === "FAILED") {
      throw new TransactionFailedError(sent.hash, res.resultXdr?.result.type ?? "failed");
    }
    throw new TransactionFailedError(sent.hash, "not confirmed in time; check the explorer");
  }
}
