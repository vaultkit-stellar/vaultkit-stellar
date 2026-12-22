"use client";

import { formatAmount, parseAmount, type StreamInfo, type VaultInfo } from "@vaultkit-stellar/sdk";
import { useId, useState } from "react";
import { formatDate, formatDuration } from "@/lib/format";
import { useAsync, useNow, useTransaction } from "@/lib/hooks";
import { streamClient, vaultClient } from "@/lib/sdk";
import { useWallet } from "@/lib/wallet";
import { TxStatus } from "./TxStatus";
import { Alert, Badge, Button, Card, ExplorerLink } from "./ui";

export function StrategyPanel({ vaultId, info, code, onDone }: { vaultId: string; info: VaultInfo; code: string; onDone: () => void }) {
  const { address } = useWallet();
  const stream = useAsync<StreamInfo | null>(
    async () => {
      if (!info.strategy) return null;
      try {
        return await streamClient(info.strategy).info();
      } catch {
        return null; // Not a stream strategy; it still works through the standard interface.
      }
    },
    [info.strategy, info.invested],
  );
  const sync = useTransaction();
  const ad = info.assetDecimals;
  const s = stream.data;
  const now = BigInt(useNow());
  const active = s && s.stream.end > now && s.unreleased > 0n;

  return (
    <Card title="Strategy" id="strategy">
      {!info.strategy ? (
        <p className="text-sm text-slate-600">No strategy. All assets stay idle in the vault, so every share can be withdrawn at any time and the share price only changes through rounding.</p>
      ) : (
        <div className="space-y-4 text-sm">
          <div className="flex flex-wrap items-center gap-2">
            <ExplorerLink kind="contract" id={info.strategy} />
            {s ? <Badge tone="sky">Stream strategy</Badge> : stream.loading ? null : <Badge>Custom strategy</Badge>}
            {info.emergency && <Badge tone="red">Emergency exit</Badge>}
          </div>
          {s && (
            <>
              <Alert kind="info">
                Yield here is a reward stream paid by the sponsor <ExplorerLink kind="account" id={s.sponsor} />. It is not lending income: when the stream ends, the share price stops growing.
              </Alert>
              <dl className="grid grid-cols-2 gap-3 sm:grid-cols-3">
                <div>
                  <dt className="text-slate-500">Status</dt>
                  <dd className="font-medium">{active ? "Streaming" : "Not streaming"}</dd>
                </div>
                <div>
                  <dt className="text-slate-500">Rate</dt>
                  <dd className="font-medium tabular-nums">
                    {active ? `${formatAmount(s.ratePerSecond * 86_400n, ad, 4)} ${code}/day` : "—"}
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Ends</dt>
                  <dd className="font-medium">{s.stream.end > 0n ? formatDate(s.stream.end) : "—"}</dd>
                </div>
                <div>
                  <dt className="text-slate-500">Still to be paid</dt>
                  <dd className="font-medium tabular-nums">
                    {formatAmount(s.unreleased, ad, 4)} {code}
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Vault principal</dt>
                  <dd className="font-medium tabular-nums">
                    {formatAmount(s.principal, ad, 4)} {code}
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Funded in total</dt>
                  <dd className="font-medium tabular-nums">
                    {formatAmount(s.totalFunded, ad, 4)} {code}
                  </dd>
                </div>
              </dl>
            </>
          )}
          <div className="border-t border-slate-100 pt-4">
            <p className="text-slate-600">
              <strong>Sync</strong> records gains or losses since the last report and saves a share price snapshot. Anyone can call it.
            </p>
            {address ? (
              <Button
                variant="secondary"
                className="mt-2"
                disabled={sync.busy}
                onClick={async () => {
                  if (await sync.run(() => vaultClient(vaultId).prepareSync(address))) onDone();
                }}
              >
                Sync now
              </Button>
            ) : (
              <p className="mt-1 text-slate-500">Connect a wallet to call sync.</p>
            )}
            <TxStatus status={sync.status} />
          </div>
          {s && address === s.sponsor && <FundStream strategy={info.strategy} sponsor={address} decimals={ad} code={code} onDone={() => { stream.reload(); onDone(); }} />}
        </div>
      )}
    </Card>
  );
}

function FundStream({ strategy, sponsor, decimals, code, onDone }: { strategy: string; sponsor: string; decimals: number; code: string; onDone: () => void }) {
  const [amount, setAmount] = useState("");
  const [days, setDays] = useState("30");
  const tx = useTransaction();
  const amountId = useId();
  const daysId = useId();
  let parsed: bigint | null = null;
  try {
    parsed = amount ? parseAmount(amount, decimals) : null;
  } catch {
    parsed = null;
  }
  const d = Number(days);
  const valid = parsed !== null && parsed > 0n && Number.isInteger(d) && d >= 1 && d <= 1825;
  return (
    <form
      className="space-y-3 border-t border-slate-100 pt-4"
      onSubmit={async (e) => {
        e.preventDefault();
        if (!valid) return;
        const end = BigInt(Math.floor(Date.now() / 1000) + d * 86_400);
        if (await tx.run(() => streamClient(strategy).prepareFund(sponsor, parsed!, end))) {
          setAmount("");
          onDone();
        }
      }}
    >
      <p className="font-medium">Top up the reward stream (you are the sponsor)</p>
      <p className="text-slate-600">Rewards still unpaid are carried over into the new stream.</p>
      <div className="grid gap-3 sm:grid-cols-2">
        <div>
          <label htmlFor={amountId} className="mb-1 block">
            Amount ({code})
          </label>
          <input id={amountId} inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2" />
        </div>
        <div>
          <label htmlFor={daysId} className="mb-1 block">
            Paid out over (days)
          </label>
          <input id={daysId} inputMode="numeric" value={days} onChange={(e) => setDays(e.target.value)} className="w-full rounded-lg border border-slate-300 px-3 py-2" />
        </div>
      </div>
      {valid && <p className="text-slate-500">About {formatAmount(parsed! / BigInt(d), decimals, 4)} {code} per day for {formatDuration(d * 86_400)}.</p>}
      <Button type="submit" disabled={!valid || tx.busy}>
        Fund stream
      </Button>
      <TxStatus status={tx.status} />
    </form>
  );
}
