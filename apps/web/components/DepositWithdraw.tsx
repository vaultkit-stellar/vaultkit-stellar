"use client";

import { applyBps, checkSlippage, formatAmount, parseAmount, SlippageError, type VaultInfo } from "@vaultkit-stellar/sdk";
import { useId, useState } from "react";
import { describeError } from "@/lib/errors";
import { useAsync, useDebounced, useTransaction } from "@/lib/hooks";
import { tokenClient, vaultClient } from "@/lib/sdk";
import { useWallet } from "@/lib/wallet";
import { AccountStatus } from "./AccountStatus";
import { TxStatus } from "./TxStatus";
import { Alert, Button, Card } from "./ui";
import { WalletButton } from "./Header";

const TOLERANCES = [10, 50, 100];

function tryParse(s: string, decimals: number): bigint | null {
  if (!s.trim()) return null;
  try {
    return parseAmount(s, decimals);
  } catch {
    return null;
  }
}

export function DepositWithdraw({ vaultId, info, code, onDone }: { vaultId: string; info: VaultInfo; code: string; onDone: () => void }) {
  const { address } = useWallet();
  const [tab, setTab] = useState<"deposit" | "withdraw">("deposit");
  const [amount, setAmount] = useState("");
  const [toleranceBps, setToleranceBps] = useState(50);
  const [notice, setNotice] = useState<string | null>(null);
  const tx = useTransaction();
  const inputId = useId();
  const tolId = useId();
  const vault = vaultClient(vaultId);
  const ad = info.assetDecimals;

  const balances = useAsync(
    async () => {
      const [assetBal, shares, maxWithdraw, maxRedeem, maxDeposit] = await Promise.all([
        tokenClient(info.asset).balance(address!).catch(() => 0n),
        vault.balance(address!),
        vault.maxWithdraw(address!),
        vault.maxRedeem(address!),
        vault.maxDeposit(address!),
      ]);
      const sharesValue = shares > 0n ? await vault.previewRedeem(shares) : 0n;
      return { assetBal, shares, maxWithdraw, maxRedeem, maxDeposit, sharesValue };
    },
    [address, vaultId, info.totalAssets],
    { enabled: Boolean(address) },
  );

  const parsed = tryParse(amount, ad);
  const debounced = useDebounced(parsed, 350);
  const b = balances.data;
  // Withdrawing everything uses redeem so no dust of shares is left behind.
  const redeemAll = tab === "withdraw" && b !== undefined && parsed !== null && parsed === b.maxWithdraw && b.maxRedeem === b.shares && b.shares > 0n;

  const quote = useAsync(
    async () => {
      if (debounced === null || debounced <= 0n) return null;
      if (tab === "deposit") return { kind: "deposit" as const, value: await vault.previewDeposit(debounced) };
      if (redeemAll) return { kind: "redeem" as const, value: await vault.previewRedeem(b!.shares) };
      return { kind: "withdraw" as const, value: await vault.previewWithdraw(debounced) };
    },
    [debounced, tab, redeemAll, vaultId],
  );

  const switchTab = (t: "deposit" | "withdraw") => {
    setTab(t);
    setAmount("");
    setNotice(null);
    tx.reset();
  };

  let validation: string | null = null;
  if (amount.trim() && parsed === null) validation = `Enter an amount with at most ${ad} decimal places.`;
  else if (parsed !== null && parsed <= 0n) validation = "Enter an amount greater than zero.";
  else if (b && parsed !== null && tab === "deposit" && parsed > b.assetBal) validation = `You have ${formatAmount(b.assetBal, ad)} ${code}.`;
  else if (b && parsed !== null && tab === "deposit" && parsed > b.maxDeposit) validation = info.depositsPaused || info.emergency ? "Deposits are paused." : `The vault accepts at most ${formatAmount(b.maxDeposit, ad)} ${code} more.`;
  else if (b && parsed !== null && tab === "withdraw" && parsed > b.maxWithdraw) validation = `You can withdraw at most ${formatAmount(b.maxWithdraw, ad)} ${code} now.`;

  const submit = async () => {
    if (!address || parsed === null || validation) return;
    setNotice(null);
    const q = quote.data;
    if (!q) return;
    // Re-check the preview right before signing. Refuse if it moved against the user.
    try {
      const now =
        q.kind === "deposit" ? await vault.previewDeposit(parsed) : q.kind === "redeem" ? await vault.previewRedeem(b!.shares) : await vault.previewWithdraw(parsed);
      checkSlippage(q.value, now, toleranceBps, q.kind !== "withdraw");
    } catch (e) {
      if (e instanceof SlippageError) {
        setNotice(describeError(e));
        quote.reload();
        return;
      }
      setNotice(describeError(e));
      return;
    }
    const args = { receiver: address, from: address, owner: address, operator: address };
    const done = await tx.run(async () => {
      const prepared =
        q.kind === "deposit" ? await vault.prepareDeposit(parsed, args) : q.kind === "redeem" ? await vault.prepareRedeem(b!.shares, args) : await vault.prepareWithdraw(parsed, args);
      // The simulated result must also respect the tolerance.
      checkSlippage(q.value, BigInt(prepared.result), toleranceBps, q.kind !== "withdraw");
      return prepared;
    });
    if (done) {
      setAmount("");
      balances.reload();
      onDone();
    }
  };

  return (
    <Card title="Deposit and withdraw" id="deposit-withdraw">
      <div role="tablist" aria-label="Action" className="mb-4 grid grid-cols-2 rounded-lg bg-slate-100 p-1">
        {(["deposit", "withdraw"] as const).map((t) => (
          <button
            key={t}
            role="tab"
            type="button"
            aria-selected={tab === t}
            onClick={() => switchTab(t)}
            className={`rounded-md py-2 text-sm font-medium capitalize ${tab === t ? "bg-white shadow-sm" : "text-slate-600"}`}
          >
            {t}
          </button>
        ))}
      </div>

      {!address ? (
        <div className="space-y-3 text-sm text-slate-600">
          <p>Connect a testnet wallet to deposit or withdraw. Everything else on this page works without one.</p>
          <WalletButton />
        </div>
      ) : (
        <div className="space-y-4" role="tabpanel">
          <AccountStatus address={address} asset={info.asset} onReady={balances.reload} />
          <dl className="grid grid-cols-2 gap-3 text-sm">
            <div>
              <dt className="text-slate-500">Your {code}</dt>
              <dd className="font-medium tabular-nums">{b ? formatAmount(b.assetBal, ad, 4) : "…"}</dd>
            </div>
            <div>
              <dt className="text-slate-500">Your shares are worth</dt>
              <dd className="font-medium tabular-nums" data-testid="position-value">
                {b ? `${formatAmount(b.sharesValue, ad, 7)} ${code}` : "…"}
              </dd>
            </div>
          </dl>

          <div>
            <label htmlFor={inputId} className="mb-1 block text-sm font-medium">
              Amount in {code}
            </label>
            <div className="flex gap-2">
              <input
                id={inputId}
                inputMode="decimal"
                autoComplete="off"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                placeholder="0.0"
                aria-invalid={Boolean(validation)}
                aria-describedby={`${inputId}-help`}
                className="w-full min-w-0 rounded-lg border border-slate-300 px-3 py-2 tabular-nums"
              />
              <Button
                variant="secondary"
                disabled={!b}
                onClick={() => b && setAmount(formatAmount(tab === "deposit" ? (b.assetBal < b.maxDeposit ? b.assetBal : b.maxDeposit) : b.maxWithdraw, ad).replace(/,/g, ""))}
              >
                Max
              </Button>
            </div>
            <p id={`${inputId}-help`} className={`mt-1 text-sm ${validation ? "text-red-700" : "text-slate-500"}`}>
              {validation ??
                (quote.loading && parsed
                  ? "Updating preview…"
                  : quote.error
                    ? quote.error
                    : quote.data
                      ? quote.data.kind === "deposit"
                        ? `You receive at least ${formatAmount(applyBps(quote.data.value, 10_000 - toleranceBps), info.decimals)} shares (preview ${formatAmount(quote.data.value, info.decimals)}).`
                        : quote.data.kind === "redeem"
                          ? `Redeems all ${formatAmount(b!.shares, info.decimals)} shares for ${formatAmount(quote.data.value, ad)} ${code}.`
                          : `Burns about ${formatAmount(quote.data.value, info.decimals)} shares.`
                      : "Previews come from the vault itself and round in the vault's favour.")}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 text-sm">
            <label htmlFor={tolId} className="text-slate-600">
              Price tolerance
            </label>
            <select id={tolId} value={toleranceBps} onChange={(e) => setToleranceBps(Number(e.target.value))} className="rounded-lg border border-slate-300 px-2 py-1">
              {TOLERANCES.map((t) => (
                <option key={t} value={t}>
                  {(t / 100).toFixed(1)}%
                </option>
              ))}
            </select>
            <span className="text-slate-500">The preview is checked again before you sign.</span>
          </div>

          {notice && <Alert kind="warn">{notice}</Alert>}
          <Button className="w-full" onClick={() => void submit()} disabled={!parsed || Boolean(validation) || !quote.data || quote.loading || tx.busy}>
            {tab === "deposit" ? `Deposit ${code}` : redeemAll ? "Withdraw everything" : `Withdraw ${code}`}
          </Button>
          <TxStatus status={tx.status} />
          {tab === "withdraw" && info.liquidity < info.totalAssets && (
            <p className="text-xs text-slate-500">
              Only {formatAmount(info.liquidity, ad, 2)} of {formatAmount(info.totalAssets, ad, 2)} {code} can leave the vault right now; the rest is locked in the strategy.
            </p>
          )}
        </div>
      )}
    </Card>
  );
}
