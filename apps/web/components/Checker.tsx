"use client";

import { isContractAddress, runChecks, type CheckItem, type CheckReport } from "@vaultkit-stellar/sdk";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useId, useState } from "react";
import { DEMO_VAULT } from "@/lib/deployment";
import { describeError } from "@/lib/errors";
import { getInvoker } from "@/lib/sdk";
import { Alert, Badge, Button, Card, ExplorerLink, Spinner } from "./ui";

const TONE: Record<CheckItem["status"], "green" | "red" | "amber" | "slate"> = { pass: "green", fail: "red", warn: "amber", info: "slate" };
const GROUPS: [CheckItem["group"], string][] = [
  ["interface", "Interface"],
  ["events", "Events"],
  ["consistency", "Consistency"],
  ["rounding", "Rounding"],
  ["vaultkit", "VaultKit extensions"],
];

export function Checker() {
  const params = useSearchParams();
  const router = useRouter();
  const initial = params.get("vault") ?? "";
  const [input, setInput] = useState(initial);
  const startValid = isContractAddress(initial.trim());
  const [report, setReport] = useState<CheckReport | null>(null);
  const [running, setRunning] = useState(startValid);
  const [error, setError] = useState<string | null>(initial && !startValid ? "Enter a contract address. Vault addresses start with C." : null);
  const inputId = useId();

  const check = (vault: string) =>
    runChecks(getInvoker(), vault)
      .then((r) => {
        setReport(r);
        setError(null);
      })
      .catch((e: unknown) => setError(describeError(e)))
      .finally(() => setRunning(false));

  const run = (vault: string) => {
    setError(null);
    setReport(null);
    if (!isContractAddress(vault)) {
      setError("Enter a contract address. Vault addresses start with C.");
      return;
    }
    setRunning(true);
    void check(vault);
  };

  useEffect(() => {
    // Run once for the address in the link.
    if (startValid) void check(initial.trim());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="space-y-6">
      <Card>
        <form
          className="flex flex-col gap-3 sm:flex-row sm:items-end"
          onSubmit={(e) => {
            e.preventDefault();
            const v = input.trim();
            router.replace(`/check?vault=${encodeURIComponent(v)}`);
            run(v);
          }}
        >
          <div className="flex-1">
            <label htmlFor={inputId} className="mb-1 block text-sm font-medium">
              Vault contract address
            </label>
            <input id={inputId} value={input} onChange={(e) => setInput(e.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm" />
          </div>
          <Button type="submit" disabled={running}>
            {running ? "Checking…" : "Run checks"}
          </Button>
        </form>
        <p className="mt-2 text-sm text-slate-500">
          Contract addresses start with C. Try the demo vault:{" "}
          <button type="button" className="font-mono underline" onClick={() => setInput(DEMO_VAULT)}>
            {DEMO_VAULT.slice(0, 8)}…
          </button>
        </p>
      </Card>

      {running && <Spinner label="Reading the contract and simulating calls…" />}
      {error && <Alert kind="error">{error}</Alert>}
      {report && <ReportView report={report} />}
    </div>
  );
}

function ReportView({ report }: { report: CheckReport }) {
  const s = report.summary;
  return (
    <div className="space-y-4" data-testid="check-report">
      <Alert kind={s.fail ? "error" : s.warn ? "warn" : "success"} title={s.fail ? `${s.fail} check${s.fail === 1 ? "" : "s"} failed` : "No failed checks"}>
        <p>
          {s.pass} passed, {s.fail} failed, {s.warn} warnings, {s.info} notes for <ExplorerLink kind="contract" id={report.vault} /> at ledger {report.latestLedger.toLocaleString()}.
        </p>
        <p className="mt-1 font-medium">{report.disclaimer}</p>
      </Alert>
      {GROUPS.map(([group, title]) => {
        const items = report.items.filter((i) => i.group === group);
        if (!items.length) return null;
        return (
          <Card key={group} title={title}>
            <ul className="divide-y divide-slate-100">
              {items.map((i) => (
                <li key={i.id} className="flex flex-col gap-1 py-2 text-sm sm:flex-row sm:items-start sm:gap-3">
                  <span className="w-14 shrink-0">
                    <Badge tone={TONE[i.status]}>{i.status.toUpperCase()}</Badge>
                  </span>
                  <span className="min-w-0">
                    <span className="font-medium">{i.title}</span>
                    {i.detail && <span className="block break-words text-slate-600">{i.detail}</span>}
                  </span>
                </li>
              ))}
            </ul>
          </Card>
        );
      })}
      <p className="text-sm text-slate-500">
        Checks that need real transactions (authorization, donation attacks, event payloads from real deposits) are in the Rust conformance kit, <code>crates/vault-conformance</code>. The same read-only checks
        run from a terminal with <code>vaultkit-check {report.vault.slice(0, 6)}…</code>.
      </p>
    </div>
  );
}
