import type { Metadata } from "next";
import { ExplorerLink, PageHeader } from "@/components/ui";
import { DEPLOYMENT } from "@/lib/deployment";

export const metadata: Metadata = { title: "Docs" };

export default function DocsPage() {
  const c = DEPLOYMENT.contracts;
  return (
    <article className="prose-vk max-w-3xl">
      <PageHeader title="How VaultKit works">A short guide to the vault, its strategies, and what can go wrong. Testnet only, unaudited.</PageHeader>

      <h2>What a vault is</h2>
      <p>
        A vault holds one asset, for example XLM. When you deposit, you receive <em>shares</em>: SEP-41 tokens that stand for your slice of everything the vault holds. When the vault earns, each share is
        worth more; when it loses, each share is worth less. Withdrawing burns shares and pays out their current value. VaultKit vaults follow{" "}
        <a href="https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0056.md">SEP-56</a>, Stellar&apos;s tokenized vault standard.
      </p>

      <h2>The maths</h2>
      <p>Shares and assets convert with virtual shares and a virtual asset, which protect early depositors:</p>
      <pre>
        <code>{`shares = assets × (total_supply + 10^offset) ÷ (total_assets + 1)
assets = shares × (total_assets + 1) ÷ (total_supply + 10^offset)`}</code>
      </pre>
      <ul>
        <li>Every division rounds in the vault&apos;s favour, so nobody can take out more than they put in through rounding.</li>
        <li>The <strong>decimals offset</strong> makes a donation (&quot;inflation&quot;) attack expensive: with offset 3, an attacker has to give away about 1,000 times what victims lose.</li>
        <li>Previews (<code>preview_deposit</code>, <code>preview_withdraw</code>, …) return exactly what the real call does at the same moment. The app shows them before you sign and checks them again just before signing.</li>
        <li>All amounts are whole numbers in the asset&apos;s smallest unit (7 decimals for XLM and USDC). No floating point anywhere.</li>
      </ul>

      <h2>Strategies</h2>
      <p>
        A strategy is a separate contract that receives part of the vault&apos;s assets and reports how much they are worth. The vault counts <code>idle balance + strategy value</code> as its total assets, so
        a strategy&apos;s gains and losses reach the share price immediately. <strong>Sync</strong> records the change since the last report, emits an event and saves a share price snapshot; anyone can
        call it.
      </p>
      <ul>
        <li>
          <strong>Stream strategy</strong> (shipped): holds invested assets and releases sponsor-funded rewards evenly over time. Its yield is a subsidy paid by the sponsor, not lending income.
        </li>
        <li>
          <strong>Minimum idle</strong>: the manager cannot invest below a share kept in the vault (10% by default), so small withdrawals always work.
        </li>
        <li>
          <strong>Liquidity</strong>: <code>max_withdraw</code> reports what can actually leave now (idle plus what the strategy can return). Withdrawals larger than idle pull from the strategy
          automatically.
        </li>
        <li>
          <strong>Losses</strong>: if a strategy loses money, the share price falls for everyone equally. If it returns less than promised during a withdrawal, the withdrawal fails rather than paying
          some depositors at others&apos; expense.
        </li>
      </ul>

      <h2>Admin powers and their limits</h2>
      <ul>
        <li>Changing the strategy needs a proposal and a waiting period (24 hours by default, can only be made longer, at most 30 days). While a change is pending, the vault page shows it, so depositors can leave first. In an empty vault the change applies at once.</li>
        <li>The admin can set the deposit cap, pause deposits, choose the manager and the minimum idle share.</li>
        <li>The emergency exit pulls everything the strategy can return and pauses deposits.</li>
        <li>Nobody can pause withdrawals, move depositors&apos; shares, or mint shares without assets.</li>
      </ul>

      <h2>What the app shows and where it comes from</h2>
      <ul>
        <li>All numbers come straight from Stellar testnet RPC in your browser. There is no VaultKit server and no database.</li>
        <li>Share price history comes from snapshots stored on-chain by the vault (up to 256), plus <code>synced</code> events the RPC still has. The testnet RPC keeps events for about a week; the activity list says which period it covers.</li>
        <li>If contract storage has expired, the app asks you to sign a restore transaction first.</li>
      </ul>

      <h2>Checker</h2>
      <p>
        The checker reads a vault&apos;s interface and simulates calls to compare it with SEP-56: function signatures, event topics, zero and negative inputs, and rounding direction. It is read-only and
        it is not an audit. Deeper checks that need transactions (authorization, donation attacks) live in the Rust conformance kit, which runs against your contract in tests.
      </p>
      <pre>
        <code>{`# terminal
vaultkit-check ${c.vaults[0]!.address} --json

# Rust tests
let report = vault_conformance::Kit::new(|env, asset, admin| deploy_my_vault(env, asset, admin)).run();
report.assert_passed();`}</code>
      </pre>

      <h2>Use it from code</h2>
      <p>
        The SDK lives in <code>packages/sdk</code> of the repository and is used from a clone; it is not published to npm.
      </p>
      <pre>
        <code>{`import { Invoker, TESTNET, VaultClient, parseAmount } from "@vaultkit-stellar/sdk";

const vault = new VaultClient(new Invoker(TESTNET), "${c.vaults[0]!.address}");
const shares = await vault.previewDeposit(parseAmount("10", 7));
const tx = await vault.prepareDeposit(parseAmount("10", 7), { receiver: me, from: me, operator: me });`}</code>
      </pre>

      <h2>Testnet deployment</h2>
      <ul>
        <li>
          Factory: <ExplorerLink kind="contract" id={c.factory} full />
        </li>
        {c.vaults.map((v) => (
          <li key={v.address}>
            {v.name}: <ExplorerLink kind="contract" id={v.address} full />
          </li>
        ))}
        <li>
          Deployed {DEPLOYMENT.deployedAt} by <code>scripts/deploy-testnet.sh</code>. Status: {DEPLOYMENT.status}.
        </li>
      </ul>

      <h2>Known limits</h2>
      <ul>
        <li>Testnet only. No audit has been done. Do not use with real funds.</li>
        <li>One strategy per vault. No performance fees. No withdrawal queue for illiquid strategies.</li>
        <li>The stream strategy is the only shipped strategy; its yield is paid by its sponsor.</li>
        <li>The app formats amounts using the asset&apos;s decimals; it has been exercised with 7-decimal assets.</li>
      </ul>
    </article>
  );
}
