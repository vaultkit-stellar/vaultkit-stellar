import { formatAmount } from "@vaultkit-stellar/sdk";
import { percent } from "@/lib/format";

export function AllocationBar({ idle, invested, decimals, code }: { idle: bigint; invested: bigint; decimals: number; code: string }) {
  const total = idle + invested;
  const investedPct = total > 0n ? Number((invested * 10_000n) / total) / 100 : 0;
  return (
    <div>
      <div className="flex h-3 overflow-hidden rounded-full bg-slate-200" role="img" aria-label={`${percent(idle, total)} idle, ${percent(invested, total)} invested`}>
        <div className="bg-brand-600" style={{ width: `${investedPct}%` }} />
      </div>
      <dl className="mt-2 grid grid-cols-2 gap-2 text-sm">
        <div>
          <dt className="flex items-center gap-1 text-slate-500">
            <span aria-hidden className="h-2 w-2 rounded-full bg-slate-300" /> Idle in the vault
          </dt>
          <dd className="font-medium tabular-nums">
            {formatAmount(idle, decimals, 2)} {code} ({percent(idle, total)})
          </dd>
        </div>
        <div>
          <dt className="flex items-center gap-1 text-slate-500">
            <span aria-hidden className="h-2 w-2 rounded-full bg-brand-600" /> In the strategy
          </dt>
          <dd className="font-medium tabular-nums">
            {formatAmount(invested, decimals, 2)} {code} ({percent(invested, total)})
          </dd>
        </div>
      </dl>
    </div>
  );
}
