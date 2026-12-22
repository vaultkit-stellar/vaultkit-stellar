import { Asset, BASE_FEE, Operation, StrKey, TransactionBuilder, xdr } from "@stellar/stellar-sdk";
import { arg, Invoker } from "./invoker.js";

/** SEP-41 token (including Stellar Asset Contracts) reads. */
export class TokenClient {
  constructor(
    readonly invoker: Invoker,
    readonly contractId: string,
  ) {}

  async balance(id: string): Promise<bigint> {
    return BigInt(await this.invoker.read<bigint>(this.contractId, "balance", [arg.address(id)]));
  }
  async decimals(): Promise<number> {
    return Number(await this.invoker.read<number>(this.contractId, "decimals"));
  }
  symbol(): Promise<string> {
    return this.invoker.read(this.contractId, "symbol");
  }
  name(): Promise<string> {
    return this.invoker.read(this.contractId, "name");
  }
}

/**
 * Whether a classic account holds a trustline for `code:issuer`. Native XLM
 * and contract (C...) holders never need one.
 */
export async function hasTrustline(invoker: Invoker, account: string, code: string, issuer: string | null): Promise<boolean> {
  if (!issuer || !StrKey.isValidEd25519PublicKey(account)) return true;
  const key = xdr.LedgerKey.trustline(
    new xdr.LedgerKeyTrustLine({
      accountId: xdr.PublicKey.publicKeyTypeEd25519(StrKey.decodeEd25519PublicKey(account)),
      asset: new Asset(code, issuer).toTrustLineXDRObject(),
    }),
  );
  const res = await invoker.server.getLedgerEntries(key);
  return res.entries.length > 0;
}

/** Whether a classic account exists on the network. */
export async function accountExists(invoker: Invoker, account: string): Promise<boolean> {
  try {
    await invoker.server.getAccount(account);
    return true;
  } catch {
    return false;
  }
}

/** Builds a classic transaction adding a trustline for `code:issuer`. */
export async function prepareAddTrustline(invoker: Invoker, account: string, code: string, issuer: string): Promise<string> {
  const source = await invoker.server.getAccount(account);
  return new TransactionBuilder(source, { fee: BASE_FEE, networkPassphrase: invoker.network.networkPassphrase })
    .addOperation(Operation.changeTrust({ asset: new Asset(code, issuer) }))
    .setTimeout(300)
    .build()
    .toXDR();
}
