"use client";

import { applyBps, formatAmount, I128_MAX, isContractAddress, isValidAddress, parseAmount, type PreparedTransaction, type VaultInfo } from "@vaultkit-stellar/sdk";
import { useId, useState, type ReactNode } from "react";
import { formatDate, formatDuration, isNoCap, short } from "@/lib/format";
import { useNow, useTransaction } from "@/lib/hooks";
import { vaultClient } from "@/lib/sdk";
import { useWallet } from "@/lib/wallet";
import { TxStatus } from "./TxStatus";
import { Button, Card } from "./ui";

/** A one-field form that sends one transaction. */
function ActionForm({
  label,
  help,
  placeholder,
  button,
  variant = "secondary",
  validate,
  prepare,
  onDone,
  noInput = false,
}: {
  label: string;
  help?: ReactNode;
  placeholder?: string;
  button: string;
  variant?: "secondary" | "danger" | "primary";
  validate?: (v: string) => string | null;
  prepare: (v: string) => Promise<PreparedTransaction<unknown>>;
  onDone: () => void;
  noInput?: boolean;
}) {
  const [value, setValue] = useState("");
  const tx = useTransaction();
  const id = useId();
  const error = !noInput && value && validate ? validate(value) : null;
  return (
    <form
      className="space-y-2 rounded-lg border border-slate-200 p-3"
      onSubmit={async (e) => {
        e.preventDefault();
        if (error || (!noInput && !value)) return;
        if (await tx.run(() => prepare(value))) {
          setValue("");
          onDone();
        }
      }}
    >
      <label htmlFor={id} className="block text-sm font-medium">
        {label}
      </label>
      {help && <p className="text-xs text-slate-500">{help}</p>}
      <div className="flex gap-2">
        {!noInput && (
          <input
            id={id}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            placeholder={placeholder}
            aria-invalid={Boolean(error)}
            className="w-full min-w-0 rounded-lg border border-slate-300 px-3 py-2 text-sm"
          />
        )}
        <Button type="submit" variant={variant} disabled={tx.busy || Boolean(error) || (!noInput && !value)} id={noInput ? id : undefined}>
          {button}
        </Button>
      </div>
      {error && <p className="text-xs text-red-700">{error}</p>}
      <TxStatus status={tx.status} />
    </form>
  );
}

export function ManagePanel({ vaultId, info, code, onDone }: { vaultId: string; info: VaultInfo; code: string; onDone: () => void }) {
  const { address } = useWallet();
  const vault = vaultClient(vaultId);
  const ad = info.assetDecimals;
  const isAdmin = address === info.admin;
  const isManager = address === info.manager;
  const amount = (v: string) => {
    try {
      return parseAmount(v, ad) > 0n ? null : "Enter an amount greater than zero.";
    } catch (e) {
      return (e as Error).message;
    }
  };
  const nowSec = BigInt(useNow());
  const maxInvest = (() => {
    const keep = applyBps(info.totalAssets, info.minIdleBps);
    return info.idle > keep ? info.idle - keep : 0n;
  })();

  return (
    <Card title="Management" id="management">
      <div className="space-y-2 text-sm text-slate-600">
        <p>
          <strong>Manager</strong> {short(info.manager)} invests and divests. <strong>Admin</strong> {short(info.admin)} changes the strategy (after the delay), sets the cap, pauses
          deposits and can trigger an emergency exit. Nobody can pause withdrawals.
        </p>
        {!address && <p>Connect the admin or manager wallet to use these controls.</p>}
        {address && !isAdmin && !isManager && <p>Your wallet is neither the admin nor the manager of this vault, so these controls are hidden.</p>}
      </div>

      {(isManager || isAdmin) && (
        <div className="mt-4 grid gap-3 md:grid-cols-2">
          {isManager && info.strategy && (
            <>
              <ActionForm
                label={`Invest (${code})`}
                help={`Moves idle assets into the strategy. Up to ${formatAmount(maxInvest, ad, 4)} ${code} keeps ${info.minIdleBps / 100}% idle.`}
                placeholder="0.0"
                button="Invest"
                validate={amount}
                prepare={(v) => vault.prepareInvest(address!, parseAmount(v, ad))}
                onDone={onDone}
              />
              <ActionForm
                label={`Divest (${code})`}
                help={`Pulls assets back from the strategy. ${formatAmount(info.invested, ad, 4)} ${code} is invested.`}
                placeholder="0.0"
                button="Divest"
                validate={amount}
                prepare={(v) => vault.prepareDivest(address!, parseAmount(v, ad))}
                onDone={onDone}
              />
            </>
          )}
          {isAdmin && (
            <>
              {info.hasPendingStrategy ? (
                <div className="space-y-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm">
                  <p className="font-medium">Pending: {info.pendingStrategy ? `switch to ${short(info.pendingStrategy)}` : "remove the strategy"}</p>
                  <p>{info.pendingStrategyEta <= nowSec ? "The delay has passed." : `Can be accepted from ${formatDate(info.pendingStrategyEta)}.`}</p>
                  <div className="flex flex-wrap gap-2">
                    <ActionForm label="Accept the change" button="Accept" noInput variant="primary" prepare={() => vault.prepareAcceptStrategy(address!)} onDone={onDone} />
                    <ActionForm label="Cancel the change" button="Cancel" noInput prepare={() => vault.prepareCancelStrategy(address!)} onDone={onDone} />
                  </div>
                </div>
              ) : (
                <ActionForm
                  label="Propose a strategy"
                  help={`Contract address of the new strategy, or "none" to remove it. ${info.totalSupply === 0n ? "The vault is empty, so it applies at once." : `Depositors get ${formatDuration(info.strategyDelay)} to react before it can be accepted.`}`}
                  placeholder="C… or none"
                  button="Propose"
                  validate={(v) => (v.trim().toLowerCase() === "none" || isContractAddress(v) ? null : "Enter a contract address (C…) or none.")}
                  prepare={(v) => vault.prepareProposeStrategy(address!, v.trim().toLowerCase() === "none" ? null : v.trim())}
                  onDone={onDone}
                />
              )}
              <ActionForm
                label={`Deposit cap (${code})`}
                help={`Now ${isNoCap(info.depositCap) ? "no cap" : `${formatAmount(info.depositCap, ad)} ${code}`}. Enter "none" for no cap.`}
                placeholder="100000 or none"
                button="Set cap"
                validate={(v) => (v.trim().toLowerCase() === "none" ? null : amount(v))}
                prepare={(v) => vault.prepareSetDepositCap(address!, v.trim().toLowerCase() === "none" ? I128_MAX : parseAmount(v, ad))}
                onDone={onDone}
              />
              {info.emergency ? null : <ActionForm
                label={info.depositsPaused ? "Resume deposits" : "Pause deposits"}
                help="Withdrawals are never paused."
                button={info.depositsPaused ? "Resume" : "Pause"}
                noInput
                prepare={() => vault.preparePauseDeposits(address!, !info.depositsPaused)}
                onDone={onDone}
              />}
              <ActionForm
                label="Manager"
                help="Account that may invest and divest."
                placeholder="G… or C…"
                button="Set manager"
                validate={(v) => (isValidAddress(v) ? null : "Not a valid Stellar address.")}
                prepare={(v) => vault.prepareSetManager(address!, v.trim())}
                onDone={onDone}
              />
              <ActionForm
                label="Minimum idle (%)"
                help={`Share of assets kept in the vault for withdrawals. Now ${info.minIdleBps / 100}%.`}
                placeholder="10"
                button="Set"
                validate={(v) => (/^\d+(\.\d{1,2})?$/.test(v.trim()) && Number(v) <= 100 ? null : "Enter a percentage between 0 and 100.")}
                prepare={(v) => vault.prepareSetMinIdleBps(address!, Math.round(Number(v) * 100))}
                onDone={onDone}
              />
              <ActionForm
                label="Strategy delay (hours)"
                help={`Now ${formatDuration(info.strategyDelay)}. It can only grow, up to 30 days.`}
                placeholder="48"
                button="Set"
                validate={(v) => (/^\d+$/.test(v.trim()) && BigInt(v) * 3600n > info.strategyDelay && Number(v) <= 720 ? null : "Enter whole hours, longer than now and at most 720.")}
                prepare={(v) => vault.prepareSetStrategyDelay(address!, BigInt(v.trim()) * 3600n)}
                onDone={onDone}
              />
              {info.emergency ? (
                <ActionForm label="End emergency" help="Re-enables investing. Deposits stay paused until you resume them afterwards." button="End emergency" noInput prepare={() => vault.prepareEndEmergency(address!)} onDone={onDone} />
              ) : (
                <ActionForm
                  label="Emergency exit"
                  help="Pulls everything the strategy can return and pauses deposits. Withdrawals stay open."
                  button="Emergency exit"
                  variant="danger"
                  noInput
                  prepare={() => vault.prepareEmergencyExit(address!)}
                  onDone={onDone}
                />
              )}
            </>
          )}
        </div>
      )}
    </Card>
  );
}
