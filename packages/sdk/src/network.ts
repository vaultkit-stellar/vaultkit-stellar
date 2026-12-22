/** Network settings. VaultKit is deployed on testnet only. */
export interface NetworkConfig {
  name: "testnet";
  rpcUrl: string;
  networkPassphrase: string;
  friendbotUrl: string;
  explorerUrl: string;
}

export const TESTNET: NetworkConfig = {
  name: "testnet",
  rpcUrl: "https://soroban-testnet.stellar.org",
  networkPassphrase: "Test SDF Network ; September 2015",
  friendbotUrl: "https://friendbot.stellar.org",
  explorerUrl: "https://stellar.expert/explorer/testnet",
};

/** Well-known testnet assets. */
export const TESTNET_ASSETS = {
  XLM: {
    code: "XLM",
    contract: "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC",
    issuer: null,
    decimals: 7,
  },
  USDC: {
    code: "USDC",
    contract: "CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA",
    issuer: "GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5",
    decimals: 7,
  },
} as const;

export function explorerLink(network: NetworkConfig, kind: "contract" | "tx" | "account", id: string): string {
  return `${network.explorerUrl}/${kind}/${id}`;
}
