import Link from "next/link";
import { ButtonLink, Card, ExplorerLink } from "@/components/ui";
import { DemoStats } from "@/components/DemoStats";
import { DEMO_VAULT, DEPLOYMENT } from "@/lib/deployment";

const FEATURES = [
  { title: "Create a vault", body: "Pick an asset, a deposit cap, a decimals offset and an optional strategy. Each choice comes with a plain explanation of its risk.", href: "/create" },
  { title: "Deposit and withdraw", body: "See exactly how many shares you get before you sign. The preview is checked again right before signing.", href: `/vaults/${DEMO_VAULT}` },
  { title: "Watch the strategy", body: "Idle versus invested funds, sync, emergency exit, pending changes and the admin's powers are all on the vault page.", href: `/vaults/${DEMO_VAULT}#strategy` },
  { title: "Check any vault", body: "Read-only checks of a deployed SEP-56 vault against the standard. Nothing is signed. Not an audit.", href: "/check" },
];

export default function Home() {
  return (
    <div className="space-y-12">
      <section className="grid items-center gap-8 lg:grid-cols-2">
        <div>
          <p className="text-sm font-semibold uppercase tracking-wide text-brand-700">SEP-56 tokenized vaults on Stellar testnet</p>
          <h1 className="mt-2 text-3xl font-bold tracking-tight sm:text-5xl">Vaults you can read before you trust them.</h1>
          <p className="mt-4 text-lg text-slate-600">
            VaultKit lets anyone create a tokenized vault, deposit into it, plug in a strategy, and check that a deployed vault follows the standard. Shares are SEP-41 tokens; the maths rounds in the
            vault&apos;s favour and resists donation attacks.
          </p>
          <div className="mt-6 flex flex-wrap gap-3">
            <ButtonLink href={`/vaults/${DEMO_VAULT}`}>Open the demo vault</ButtonLink>
            <ButtonLink href="/docs" variant="secondary">
              How it works
            </ButtonLink>
          </div>
          <p className="mt-4 text-sm text-slate-500">No wallet needed to look around. Connect a testnet wallet to deposit.</p>
        </div>
        <DemoStats />
      </section>

      <section aria-labelledby="features-title">
        <h2 id="features-title" className="sr-only">
          What you can do
        </h2>
        <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {FEATURES.map((f) => (
            <li key={f.title}>
              <Link href={f.href} className="block h-full rounded-xl border border-slate-200 bg-white p-5 hover:border-brand-500">
                <h3 className="font-semibold">{f.title}</h3>
                <p className="mt-2 text-sm text-slate-600">{f.body}</p>
              </Link>
            </li>
          ))}
        </ul>
      </section>

      <Card title="Proof it works on testnet">
        <p className="text-sm text-slate-600">
          The deployment script creates a vault, deposits 100 XLM, invests in a stream strategy, lets rewards accrue, syncs and redeems. It got back{" "}
          {(Number(DEPLOYMENT.smokeTest.redeemedStroops) / 1e7).toFixed(7)} XLM for {(Number(DEPLOYMENT.smokeTest.depositedStroops) / 1e7).toFixed(0)} XLM in. Redeem transaction:{" "}
          <ExplorerLink kind="tx" id={DEPLOYMENT.transactions.smoke_redeem} />. Factory: <ExplorerLink kind="contract" id={DEPLOYMENT.contracts.factory} />.
        </p>
      </Card>
    </div>
  );
}
