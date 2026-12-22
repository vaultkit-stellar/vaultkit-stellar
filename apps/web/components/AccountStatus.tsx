"use client";

import { accountExists, hasTrustline, prepareAddTrustline } from "@vaultkit-stellar/sdk";
import { useState } from "react";
import { NETWORK, knownAsset } from "@/lib/deployment";
import { describeError } from "@/lib/errors";
import { useAsync, useTransaction } from "@/lib/hooks";
import { getInvoker } from "@/lib/sdk";
import { TxStatus } from "./TxStatus";
import { Alert, Button } from "./ui";

/**
 * Shows what an account needs before it can use an asset: a funded testnet
 * account and, for issued assets such as USDC, a trustline.
 * Renders nothing when the account is ready.
 */
export function AccountStatus({ address, asset, onReady }: { address: string; asset: string; onReady?: () => void }) {
  const known = knownAsset(asset);
  const status = useAsync(async () => {
    const invoker = getInvoker();
    const exists = await accountExists(invoker, address);
    const trust = exists && known?.issuer ? await hasTrustline(invoker, address, known.code, known.issuer) : true;
    return { exists, trust };
  }, [address, asset]);
  const tx = useTransaction();
  const [funding, setFunding] = useState<string | null>(null);

  if (status.loading && !status.data) return null;
  if (status.error) return <Alert kind="error">{status.error}</Alert>;
  if (!status.data) return null;

  if (!status.data.exists) {
    const fund = async () => {
      setFunding("Asking Friendbot for testnet XLM…");
      try {
        const res = await fetch(`${NETWORK.friendbotUrl}?addr=${encodeURIComponent(address)}`);
        if (!res.ok) throw new Error(`Friendbot answered ${res.status}`);
        setFunding(null);
        status.reload();
        onReady?.();
      } catch (e) {
        setFunding(describeError(e));
      }
    };
    return (
      <Alert kind="warn" title="This account is not on testnet yet">
        <p>Testnet accounts start with free test XLM from Friendbot.</p>
        <Button className="mt-2" onClick={() => void fund()} disabled={funding?.endsWith("…")}>
          Fund with Friendbot
        </Button>
        {funding && <p className="mt-2" aria-live="polite">{funding}</p>}
      </Alert>
    );
  }

  if (!status.data.trust && known?.issuer) {
    const add = async () => {
      const done = await tx.run(() => prepareAddTrustline(getInvoker(), address, known.code, known.issuer!));
      if (done) {
        status.reload();
        onReady?.();
      }
    };
    return (
      <Alert kind="warn" title={`Add ${known.code} to your account`}>
        <p>
          {known.code} is an issued asset. Your account needs a trustline before it can hold it. Testnet {known.code} is available from{" "}
          <a className="underline" href="https://faucet.circle.com" target="_blank" rel="noreferrer">
            Circle&apos;s faucet
          </a>
          .
        </p>
        <Button className="mt-2" onClick={() => void add()} disabled={tx.busy}>
          Add {known.code}
        </Button>
        <TxStatus status={tx.status} />
      </Alert>
    );
  }
  return null;
}
