import { FactoryClient, Invoker, StreamClient, TokenClient, VaultClient } from "@vaultkit-stellar/sdk";
import { FACTORY_ID, NETWORK } from "./deployment";

let invoker: Invoker | null = null;

/** One RPC client for the whole app. */
export function getInvoker(): Invoker {
  invoker ??= new Invoker(NETWORK);
  return invoker;
}

export const vaultClient = (id: string) => new VaultClient(getInvoker(), id);
export const factoryClient = () => new FactoryClient(getInvoker(), FACTORY_ID);
export const streamClient = (id: string) => new StreamClient(getInvoker(), id);
export const tokenClient = (id: string) => new TokenClient(getInvoker(), id);
