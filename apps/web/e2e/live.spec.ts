/**
 * Full flow on live Stellar testnet, through the real UI:
 * create a vault with a stream strategy, deposit, invest, fund rewards,
 * wait, sync, and withdraw more than was deposited.
 *
 * A fresh key is generated and funded by Friendbot for every run, and given
 * to the page's test wallet (enabled only in test builds). No secret is stored
 * anywhere. Run with: pnpm --filter web e2e --project=live
 */
import { expect, test, type Locator } from "@playwright/test";
import { Keypair } from "@stellar/stellar-sdk";
import { fetchEvents, Invoker, TESTNET, VaultClient } from "@vaultkit-stellar/sdk";

const DEPOSIT = "100";
const EARN_SECONDS = Number(process.env.E2E_EARN_SECONDS ?? 90);

async function waitDone(scope: Locator) {
  await expect(scope.getByText("Done. Transaction")).toBeVisible({ timeout: 120_000 });
}

test("create, deposit, earn and withdraw more than deposited", async ({ page }) => {
  const kp = Keypair.random();
  const fund = await fetch(`${TESTNET.friendbotUrl}?addr=${kp.publicKey()}`);
  expect(fund.ok, "Friendbot funded the test account").toBe(true);
  await page.addInitScript((secret) => {
    window.__VK_TEST_SECRET__ = secret;
  }, kp.secret());

  // 1. Create a vault through the wizard.
  await page.goto("/create");
  await expect(page.getByTestId("wallet-address")).toBeVisible();
  await page.getByRole("button", { name: "Next" }).click();
  await page.getByLabel("Vault name").fill(`E2E ${new Date().toISOString().slice(0, 16)}`);
  await page.getByLabel("Share symbol").fill("vkE2E");
  await page.getByRole("button", { name: "Next" }).click();
  await page.getByRole("button", { name: "Next" }).click();
  await page.getByLabel(/Reward stream/).check();
  await page.getByRole("button", { name: "Next" }).click();
  await page.getByRole("button", { name: "Create vault" }).click();
  await expect(page.getByText("Your vault is live on testnet")).toBeVisible({ timeout: 120_000 });
  await page.getByRole("link", { name: "Open your vault" }).click();
  await expect(page.getByTestId("vault-name")).toContainText("E2E");
  const vaultId = page.url().split("/vaults/")[1]!.split(/[?#]/)[0]!;
  console.log(`vault ${vaultId}`);

  // 2. Deposit, with the preview checked before signing.
  const dw = page.locator("#deposit-withdraw");
  await dw.getByLabel("Amount in XLM").fill(DEPOSIT);
  await expect(dw.getByText(/You receive at least/)).toBeVisible();
  await dw.getByRole("button", { name: "Deposit XLM" }).click();
  await waitDone(dw);

  // 3. Invest most of it in the stream strategy (we are the manager).
  await page.reload();
  const invest = page.locator("form", { has: page.getByLabel("Invest (XLM)") });
  await invest.getByLabel("Invest (XLM)").fill("80");
  await invest.getByRole("button", { name: "Invest" }).click();
  await waitDone(invest);

  // 4. Fund rewards as the sponsor: 10 XLM over one day.
  await page.reload();
  const fundForm = page.locator("form", { has: page.getByText("Top up the reward stream") });
  await fundForm.getByLabel("Amount (XLM)").fill("10");
  await fundForm.getByLabel("Paid out over (days)").fill("1");
  await fundForm.getByRole("button", { name: "Fund stream" }).click();
  await waitDone(fundForm);

  // 5. Let rewards accrue, then sync (anyone may call it).
  await page.waitForTimeout(EARN_SECONDS * 1000);
  await page.reload();
  const strategy = page.locator("#strategy");
  await strategy.getByRole("button", { name: "Sync now" }).click();
  await waitDone(strategy);

  // 6. The position is now worth more than the deposit; withdraw everything.
  const vault = new VaultClient(new Invoker(TESTNET), vaultId);
  const shares = await vault.balance(kp.publicKey());
  const worth = await vault.previewRedeem(shares);
  console.log(`shares ${shares}, worth ${worth} stroops`);
  expect(worth).toBeGreaterThan(1_000_000_000n);

  await page.reload();
  await dw.getByRole("tab", { name: "withdraw" }).click();
  await expect(dw.getByTestId("position-value")).not.toHaveText("…");
  await dw.getByRole("button", { name: "Max" }).click();
  await dw.getByRole("button", { name: "Withdraw everything" }).click();
  await waitDone(dw);

  // 7. Verify on chain: no shares left, and more came out than went in.
  expect(await vault.balance(kp.publicKey())).toBe(0n);
  const { events } = await fetchEvents(vault.invoker, [vaultId]);
  const deposited = events.filter((e) => e.type === "deposit").reduce((s, e) => s + (e.type === "deposit" ? e.assets : 0n), 0n);
  const withdrawn = events.filter((e) => e.type === "withdraw").reduce((s, e) => s + (e.type === "withdraw" ? e.assets : 0n), 0n);
  console.log(`deposited ${deposited}, withdrawn ${withdrawn}`);
  for (const e of events) console.log(`${e.type} ${e.txHash}`);
  expect(deposited).toBe(1_000_000_000n);
  expect(withdrawn).toBeGreaterThan(deposited);
});
