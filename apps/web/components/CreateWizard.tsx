"use client";

import { formatAmount, I128_MAX, isContractAddress, parseAmount, type VaultRecord } from "@vaultkit-stellar/sdk";
import Link from "next/link";
import { useId, useState, type ReactNode } from "react";
import { KNOWN_ASSETS } from "@/lib/deployment";
import { describeError } from "@/lib/errors";
import { useTransaction } from "@/lib/hooks";
import { factoryClient, tokenClient } from "@/lib/sdk";
import { useWallet } from "@/lib/wallet";
import { AccountStatus } from "./AccountStatus";
import { WalletButton } from "./Header";
import { TxStatus } from "./TxStatus";
import { Alert, Button, Card, ExplorerLink } from "./ui";

const STEPS = ["Asset", "Name", "Limits", "Strategy", "Review"] as const;
const bytes = (s: string) => new TextEncoder().encode(s).length;

interface Draft {
  assetChoice: string; // contract id or "custom"
  customAsset: string;
  assetCode: string;
  assetDecimals: number;
  name: string;
  symbol: string;
  cap: string; // empty = no cap
  offset: number;
  stream: boolean;
}

const OFFSETS: { value: number; label: string; risk: string }[] = [
  { value: 0, label: "0", risk: "Cheapest to attack: a donation attack is never profitable, but an attacker can still make the first depositors lose a large share of a small deposit at their own cost." },
  { value: 2, label: "2", risk: "Good for most vaults. An attacker must donate about 100 times what they want victims to lose." },
  { value: 3, label: "3 (recommended)", risk: "Strong protection. An attacker must donate about 1,000 times the loss they cause. Shares get 3 extra decimals." },
  { value: 6, label: "6", risk: "Very strong protection. Share amounts become large numbers, which some wallets display awkwardly." },
];

function Field({ label, help, children, id, error }: { label: string; help?: ReactNode; children: ReactNode; id: string; error?: string | null }) {
  return (
    <div>
      <label htmlFor={id} className="mb-1 block text-sm font-medium">
        {label}
      </label>
      {children}
      {error ? <p className="mt-1 text-sm text-red-700">{error}</p> : help ? <p className="mt-1 text-sm text-slate-500">{help}</p> : null}
    </div>
  );
}

export function CreateWizard() {
  const { address } = useWallet();
  const [step, setStep] = useState(0);
  const [d, setD] = useState<Draft>({
    assetChoice: KNOWN_ASSETS[0]!.contract,
    customAsset: "",
    assetCode: "XLM",
    assetDecimals: 7,
    name: "",
    symbol: "",
    cap: "",
    offset: 3,
    stream: true,
  });
  const [checkingAsset, setCheckingAsset] = useState(false);
  const [assetError, setAssetError] = useState<string | null>(null);
  const [created, setCreated] = useState<VaultRecord | null>(null);
  const tx = useTransaction();
  const ids = { custom: useId(), name: useId(), symbol: useId(), cap: useId() };
  const set = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));

  const asset = d.assetChoice === "custom" ? d.customAsset.trim() : d.assetChoice;
  const nameError = d.name && (bytes(d.name) > 64 ? "At most 64 bytes." : null);
  const symbolError = d.symbol && (bytes(d.symbol) > 16 ? "At most 16 bytes." : /\s/.test(d.symbol) ? "No spaces." : null);
  let capValue: bigint | null = I128_MAX;
  let capError: string | null = null;
  if (d.cap.trim()) {
    try {
      capValue = parseAmount(d.cap, d.assetDecimals);
      if (capValue <= 0n) capError = "The cap must be greater than zero.";
    } catch (e) {
      capError = describeError(e);
      capValue = null;
    }
  }

  const canNext = [
    asset && !assetError && (d.assetChoice !== "custom" || isContractAddress(asset)),
    d.name.trim() && d.symbol.trim() && !nameError && !symbolError,
    !capError && capValue !== null,
    true,
    true,
  ][step];

  const next = async () => {
    if (step === 0 && d.assetChoice === "custom") {
      // Read the token to be sure it exists and learn its decimals.
      setCheckingAsset(true);
      setAssetError(null);
      try {
        const t = tokenClient(asset);
        const [decimals, symbol] = await Promise.all([t.decimals(), t.symbol()]);
        set({ assetDecimals: decimals, assetCode: symbol });
      } catch (e) {
        setAssetError(`This contract does not answer like a SEP-41 token: ${describeError(e)}`);
        setCheckingAsset(false);
        return;
      }
      setCheckingAsset(false);
    }
    setStep((s) => s + 1);
  };

  const create = async () => {
    if (!address || capValue === null) return;
    const res = await tx.run(() =>
      factoryClient().prepareCreateVault({
        admin: address,
        asset,
        name: d.name.trim(),
        symbol: d.symbol.trim(),
        offset: d.offset,
        depositCap: capValue!,
        streamSponsor: d.stream ? address : null,
      }),
    );
    if (res) setCreated(res.result as unknown as VaultRecord);
  };

  if (created || tx.status.step === "done") {
    const addr = created && typeof created === "object" && "address" in created ? (created as { address: string }).address : null;
    return (
      <Card>
        <Alert kind="success" title="Your vault is live on testnet">
          {addr ? (
            <p>
              Address <ExplorerLink kind="contract" id={addr} full />
            </p>
          ) : null}
          {tx.status.step === "done" && (
            <p className="mt-1">
              Transaction <ExplorerLink kind="tx" id={tx.status.hash} />
            </p>
          )}
        </Alert>
        <div className="mt-4 flex flex-wrap gap-3">
          {addr && (
            <Link href={`/vaults/${addr}`} className="rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white">
              Open your vault
            </Link>
          )}
          <Link href="/vaults" className="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium">
            All vaults
          </Link>
        </div>
        {d.stream && <p className="mt-4 text-sm text-slate-600">Your stream strategy is attached. To pay rewards, deposit, invest, and fund the stream from the vault page (you are the sponsor).</p>}
      </Card>
    );
  }

  return (
    <div className="grid gap-6 lg:grid-cols-4">
      <nav aria-label="Steps" className="lg:col-span-1">
        <ol className="flex gap-2 overflow-x-auto lg:flex-col">
          {STEPS.map((s, i) => (
            <li key={s}>
              <span
                aria-current={i === step ? "step" : undefined}
                className={`flex items-center gap-2 whitespace-nowrap rounded-lg px-3 py-2 text-sm ${i === step ? "bg-brand-50 font-semibold text-brand-700" : i < step ? "text-slate-700" : "text-slate-400"}`}
              >
                <span className={`grid h-6 w-6 place-items-center rounded-full text-xs ${i <= step ? "bg-brand-600 text-white" : "bg-slate-200"}`}>{i + 1}</span>
                {s}
              </span>
            </li>
          ))}
        </ol>
      </nav>

      <Card className="lg:col-span-3" title={`Step ${step + 1}: ${STEPS[step]}`}>
        <form
          className="space-y-5"
          onSubmit={(e) => {
            e.preventDefault();
            if (step < STEPS.length - 1 && canNext) void next();
          }}
        >
          {step === 0 && (
            <fieldset className="space-y-3">
              <legend className="mb-2 text-sm text-slate-600">Which asset will depositors put in? The vault can never hold a different one.</legend>
              {KNOWN_ASSETS.map((a) => (
                <label key={a.contract} className="flex cursor-pointer items-start gap-3 rounded-lg border border-slate-200 p-3 has-[:checked]:border-brand-500 has-[:checked]:bg-brand-50">
                  <input type="radio" name="asset" className="mt-1" checked={d.assetChoice === a.contract} onChange={() => set({ assetChoice: a.contract, assetCode: a.code, assetDecimals: a.decimals })} />
                  <span>
                    <span className="font-medium">{a.code}</span>
                    <span className="block text-sm text-slate-500">
                      {a.issuer ? "Testnet USDC issued by Circle. Depositors need a USDC trustline." : "Native testnet lumens. Free from Friendbot."} <span className="font-mono text-xs">{a.contract}</span>
                    </span>
                  </span>
                </label>
              ))}
              <label className="flex cursor-pointer items-start gap-3 rounded-lg border border-slate-200 p-3 has-[:checked]:border-brand-500 has-[:checked]:bg-brand-50">
                <input type="radio" name="asset" className="mt-1" checked={d.assetChoice === "custom"} onChange={() => set({ assetChoice: "custom" })} />
                <span className="font-medium">Another SEP-41 token</span>
              </label>
              {d.assetChoice === "custom" && (
                <Field
                  id={ids.custom}
                  label="Token contract address"
                  help="The wizard reads the token's symbol and decimals before you continue. The app's amount inputs assume the decimals it reads."
                  error={assetError ?? (d.customAsset && !isContractAddress(d.customAsset) ? "Enter a contract address starting with C." : null)}
                >
                  <input id={ids.custom} value={d.customAsset} onChange={(e) => { set({ customAsset: e.target.value }); setAssetError(null); }} className="w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm" placeholder="C…" />
                </Field>
              )}
            </fieldset>
          )}

          {step === 1 && (
            <>
              <Field id={ids.name} label="Vault name" help="Shown in wallets as the share token's name. Up to 64 bytes." error={nameError || null}>
                <input id={ids.name} value={d.name} onChange={(e) => set({ name: e.target.value })} className="w-full rounded-lg border border-slate-300 px-3 py-2" placeholder={`My ${d.assetCode} vault`} />
              </Field>
              <Field id={ids.symbol} label="Share symbol" help="Short ticker for the share token, for example vkXLM. Up to 16 bytes." error={symbolError || null}>
                <input id={ids.symbol} value={d.symbol} onChange={(e) => set({ symbol: e.target.value })} className="w-full rounded-lg border border-slate-300 px-3 py-2" placeholder={`vk${d.assetCode}`} />
              </Field>
            </>
          )}

          {step === 2 && (
            <>
              <Field id={ids.cap} label={`Deposit cap in ${d.assetCode} (optional)`} help="Total assets the vault accepts. Leave empty for no cap. A cap limits how much is at risk while a new vault is unproven; you can change it later." error={capError}>
                <input id={ids.cap} inputMode="decimal" value={d.cap} onChange={(e) => set({ cap: e.target.value })} className="w-full rounded-lg border border-slate-300 px-3 py-2" placeholder="No cap" />
              </Field>
              <fieldset>
                <legend className="mb-2 text-sm font-medium">Decimals offset (inflation attack protection)</legend>
                <p className="mb-3 text-sm text-slate-500">
                  Virtual shares make the first deposit hard to manipulate. A larger offset costs an attacker more. This cannot be changed after creation.
                </p>
                <div className="space-y-2">
                  {OFFSETS.map((o) => (
                    <label key={o.value} className="flex cursor-pointer items-start gap-3 rounded-lg border border-slate-200 p-3 has-[:checked]:border-brand-500 has-[:checked]:bg-brand-50">
                      <input type="radio" name="offset" className="mt-1" checked={d.offset === o.value} onChange={() => set({ offset: o.value })} />
                      <span>
                        <span className="font-medium">Offset {o.label}</span>
                        <span className="block text-sm text-slate-600">{o.risk}</span>
                      </span>
                    </label>
                  ))}
                </div>
              </fieldset>
            </>
          )}

          {step === 3 && (
            <fieldset className="space-y-3">
              <legend className="mb-2 text-sm text-slate-600">Where does the money go? You can change this later, but only after a 24 hour notice period once people have deposited.</legend>
              <label className="flex cursor-pointer items-start gap-3 rounded-lg border border-slate-200 p-3 has-[:checked]:border-brand-500 has-[:checked]:bg-brand-50">
                <input type="radio" name="strategy" className="mt-1" checked={!d.stream} onChange={() => set({ stream: false })} />
                <span>
                  <span className="font-medium">No strategy</span>
                  <span className="block text-sm text-slate-600">Assets stay in the vault. No yield, and every depositor can always withdraw in full. Lowest risk.</span>
                </span>
              </label>
              <label className="flex cursor-pointer items-start gap-3 rounded-lg border border-slate-200 p-3 has-[:checked]:border-brand-500 has-[:checked]:bg-brand-50">
                <input type="radio" name="strategy" className="mt-1" checked={d.stream} onChange={() => set({ stream: true })} />
                <span>
                  <span className="font-medium">Reward stream (you are the sponsor)</span>
                  <span className="block text-sm text-slate-600">
                    Invested assets sit in a stream contract that you fund with rewards, paid out evenly over a period you choose. Yield comes only from what the sponsor puts in. Risk: a bug in the
                    strategy contract could lock or lose invested funds; the vault keeps at least 10% idle for withdrawals by default.
                  </span>
                </span>
              </label>
            </fieldset>
          )}

          {step === 4 && (
            <div className="space-y-4">
              <dl className="grid gap-3 text-sm sm:grid-cols-2">
                <div>
                  <dt className="text-slate-500">Asset</dt>
                  <dd className="font-medium">
                    {d.assetCode} <span className="font-mono text-xs text-slate-500">{asset}</span>
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Name and symbol</dt>
                  <dd className="font-medium">
                    {d.name} ({d.symbol})
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Deposit cap</dt>
                  <dd className="font-medium">{capValue === I128_MAX ? "No cap" : `${formatAmount(capValue ?? 0n, d.assetDecimals)} ${d.assetCode}`}</dd>
                </div>
                <div>
                  <dt className="text-slate-500">Decimals offset</dt>
                  <dd className="font-medium">
                    {d.offset} (shares have {d.assetDecimals + d.offset} decimals)
                  </dd>
                </div>
                <div>
                  <dt className="text-slate-500">Strategy</dt>
                  <dd className="font-medium">{d.stream ? "Reward stream, sponsored by you" : "None"}</dd>
                </div>
                <div>
                  <dt className="text-slate-500">Admin and manager</dt>
                  <dd className="font-medium">{address ? "Your connected wallet" : "Connect a wallet"}</dd>
                </div>
              </dl>
              <Alert kind="warn">Testnet only and unaudited. Defaults: 24 hour strategy delay, 10% minimum idle.</Alert>
              {!address ? (
                <WalletButton />
              ) : (
                <>
                  <AccountStatus address={address} asset={KNOWN_ASSETS[0]!.contract} />
                  <Button onClick={() => void create()} disabled={tx.busy}>
                    Create vault
                  </Button>
                </>
              )}
              <TxStatus status={tx.status} />
            </div>
          )}

          <div className="flex justify-between border-t border-slate-100 pt-4">
            <Button variant="secondary" onClick={() => setStep((s) => s - 1)} disabled={step === 0 || tx.busy}>
              Back
            </Button>
            {step < STEPS.length - 1 && (
              <Button type="submit" disabled={!canNext || checkingAsset}>
                {checkingAsset ? "Checking token…" : "Next"}
              </Button>
            )}
          </div>
        </form>
      </Card>
    </div>
  );
}
