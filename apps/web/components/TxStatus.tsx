"use client";

import type { TxStatus as Status } from "@/lib/hooks";
import { Alert, ExplorerLink, Spinner } from "./ui";

const LABELS: Partial<Record<Status["step"], string>> = {
  preparing: "Simulating the transaction…",
  restoring: "Some contract storage expired. Sign the restore transaction in your wallet…",
  signing: "Confirm in your wallet…",
  submitting: "Waiting for the network…",
};

export function TxStatus({ status }: { status: Status }) {
  return (
    <div aria-live="polite" className="mt-3 empty:hidden">
      {LABELS[status.step] && <Spinner label={LABELS[status.step]} />}
      {status.step === "done" && (
        <Alert kind="success">
          Done. Transaction <ExplorerLink kind="tx" id={status.hash} />
        </Alert>
      )}
      {status.step === "error" && <Alert kind="error">{status.message}</Alert>}
    </div>
  );
}
