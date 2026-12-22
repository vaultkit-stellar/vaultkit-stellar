"use client";

import { formatAmount } from "@vaultkit-stellar/sdk";
import Link from "next/link";
import { knownAsset } from "@/lib/deployment";
import { useAsync } from "@/lib/hooks";
import { factoryClient, vaultClient } from "@/lib/sdk";
import { useWallet } from "@/lib/wallet";
import { WalletButton } from "./Header";
import { Alert, ButtonLink, Card, Skeleton } from "./ui";

export function Portfolio() {
  const { address } = useWallet();
  const positions = useAsync(
    async () => {
      const vaults = await factoryClient().allVaults();
      const rows = await Promise.all(
        vaults.map(async (r) => {
          const v = vaultClient(r.address);
          const shares = await v.balance(address!);
          if (shares === 0n) return null;
          const [value, maxWithdraw, info] = await Promise.all([v.previewRedeem(shares), v.maxWithdraw(address!), v.info()]);
          return { record: r, shares, value, maxWithdraw, info };
        }),
      );
      return rows.filter((x) => x !== null);
    },
    [address],
    { enabled: Boolean(address) },
  );

  if (!address) {
    return (
      <Card>
        <p className="mb-3 text-slate-600">Connect a testnet wallet to see your positions.</p>
        <WalletButton />
      </Card>
    );
  }
  if (positions.loading && !positions.data) {
    return (
      <div className="space-y-3" aria-busy>
        <Skeleton className="h-16 w-full" />
        <Skeleton className="h-16 w-full" />
        <span className="sr-only">Loading positions</span>
      </div>
    );
  }
  if (positions.error) return <Alert kind="error">{positions.error}</Alert>;
  if (!positions.data?.length) {
    return (
      <div className="rounded-xl border border-dashed border-slate-300 bg-white p-8 text-center">
        <p className="font-medium">You have no vault shares yet.</p>
        <div className="mt-4">
          <ButtonLink href="/vaults">Browse vaults</ButtonLink>
        </div>
      </div>
    );
  }
  return (
    <div className="overflow-x-auto rounded-xl border border-slate-200 bg-white">
      <table className="w-full text-left text-sm">
        <caption className="sr-only">Your vault positions</caption>
        <thead className="bg-slate-50 text-slate-500">
          <tr>
            <th scope="col" className="px-4 py-3 font-medium">Vault</th>
            <th scope="col" className="px-4 py-3 font-medium">Shares</th>
            <th scope="col" className="px-4 py-3 font-medium">Value now</th>
            <th scope="col" className="px-4 py-3 font-medium">Withdrawable now</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-slate-100">
          {positions.data.map((p) => {
            const code = knownAsset(p.record.asset)?.code ?? "";
            return (
              <tr key={p.record.address}>
                <td className="px-4 py-3">
                  <Link href={`/vaults/${p.record.address}`} className="font-medium text-brand-700 underline">
                    {p.record.name}
                  </Link>
                </td>
                <td className="px-4 py-3 tabular-nums">
                  {formatAmount(p.shares, p.info.decimals, 4)} {p.record.symbol}
                </td>
                <td className="px-4 py-3 tabular-nums">
                  {formatAmount(p.value, p.info.assetDecimals, 7)} {code}
                </td>
                <td className="px-4 py-3 tabular-nums">
                  {formatAmount(p.maxWithdraw, p.info.assetDecimals, 7)} {code}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
