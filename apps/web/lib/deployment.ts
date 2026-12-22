import deployment from "../../../deployments/testnet.json";
import { TESTNET, TESTNET_ASSETS } from "@vaultkit-stellar/sdk";

/** Addresses from the last run of scripts/deploy-testnet.sh. */
export const DEPLOYMENT = deployment;
export const FACTORY_ID = process.env.NEXT_PUBLIC_FACTORY_ID || deployment.contracts.factory;
export const RPC_URL = process.env.NEXT_PUBLIC_RPC_URL || TESTNET.rpcUrl;
export const NETWORK = { ...TESTNET, rpcUrl: RPC_URL };
export const DEMO_VAULT = deployment.contracts.vaults[0]!.address;

export interface KnownAsset {
  code: string;
  contract: string;
  issuer: string | null;
  decimals: number;
}

export const KNOWN_ASSETS: KnownAsset[] = [TESTNET_ASSETS.XLM, TESTNET_ASSETS.USDC];

export function knownAsset(contract: string): KnownAsset | undefined {
  return KNOWN_ASSETS.find((a) => a.contract === contract);
}
