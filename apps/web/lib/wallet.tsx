"use client";

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { NETWORK } from "./deployment";

interface WalletState {
  address: string | null;
  /** True while the wallet library loads or a connection is in progress. */
  connecting: boolean;
  error: string | null;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
  /** Signs a transaction envelope and returns the signed envelope. */
  sign: (xdr: string) => Promise<string>;
}

const WalletContext = createContext<WalletState | null>(null);
const STORAGE_KEY = "vaultkit.wallet";

type Kit = typeof import("@creit.tech/stellar-wallets-kit/sdk").StellarWalletsKit;

declare global {
  interface Window {
    /** Set only by the Playwright tests, and read only in test builds. */
    __VK_TEST_SECRET__?: string;
  }
}

/** Test builds can sign with a key injected by Playwright. Never enabled in production builds. */
function testSecret(): string | null {
  if (process.env.NEXT_PUBLIC_VK_TEST_WALLET !== "1" || typeof window === "undefined") return null;
  return window.__VK_TEST_SECRET__ ?? null;
}

export function WalletProvider({ children }: { children: ReactNode }) {
  const [address, setAddress] = useState<string | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const kitRef = useRef<Kit | null>(null);

  // The kit touches `window`, so it is loaded in the browser only.
  const loadKit = useCallback(async (): Promise<Kit> => {
    if (kitRef.current) return kitRef.current;
    const [{ StellarWalletsKit }, { defaultModules }, { Networks }] = await Promise.all([
      import("@creit.tech/stellar-wallets-kit/sdk"),
      import("@creit.tech/stellar-wallets-kit/modules/utils"),
      import("@creit.tech/stellar-wallets-kit/types"),
    ]);
    StellarWalletsKit.init({ modules: defaultModules(), network: Networks.TESTNET });
    kitRef.current = StellarWalletsKit;
    return StellarWalletsKit;
  }, []);

  useEffect(() => {
    const secret = testSecret();
    if (secret) {
      void import("@stellar/stellar-sdk").then(({ Keypair }) => setAddress(Keypair.fromSecret(secret).publicKey()));
      return;
    }
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (!saved) return;
    let cancelled = false;
    (async () => {
      try {
        const kit = await loadKit();
        kit.setWallet(saved);
        const { address } = await kit.getAddress();
        if (!cancelled) setAddress(address);
      } catch {
        window.localStorage.removeItem(STORAGE_KEY);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [loadKit]);

  const connect = useCallback(async () => {
    setError(null);
    setConnecting(true);
    try {
      const kit = await loadKit();
      const { address } = await kit.authModal();
      setAddress(address);
      window.localStorage.setItem(STORAGE_KEY, kit.selectedModule.productId);
    } catch (e) {
      const msg = (e as { message?: string }).message;
      setError(msg && !/closed|cancel/i.test(msg) ? msg : null);
    } finally {
      setConnecting(false);
    }
  }, [loadKit]);

  const disconnect = useCallback(async () => {
    window.localStorage.removeItem(STORAGE_KEY);
    setAddress(null);
    if (kitRef.current) await kitRef.current.disconnect().catch(() => undefined);
  }, []);

  const sign = useCallback(
    async (xdr: string) => {
      const secret = testSecret();
      if (secret) {
        const { Keypair, TransactionBuilder } = await import("@stellar/stellar-sdk");
        const tx = TransactionBuilder.fromXDR(xdr, NETWORK.networkPassphrase);
        tx.sign(Keypair.fromSecret(secret));
        return tx.toXDR();
      }
      if (!address) throw new Error("Connect a wallet first.");
      const kit = await loadKit();
      const { signedTxXdr } = await kit.signTransaction(xdr, { networkPassphrase: NETWORK.networkPassphrase, address });
      return signedTxXdr;
    },
    [address, loadKit],
  );

  const value = useMemo(() => ({ address, connecting, error, connect, disconnect, sign }), [address, connecting, error, connect, disconnect, sign]);
  return <WalletContext.Provider value={value}>{children}</WalletContext.Provider>;
}

export function useWallet(): WalletState {
  const ctx = useContext(WalletContext);
  if (!ctx) throw new Error("useWallet must be used inside WalletProvider");
  return ctx;
}
