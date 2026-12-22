import { expect, test } from "@playwright/test";
import deployment from "../../../deployments/testnet.json" with { type: "json" };
import { save, useRecordedRpc } from "./rpc";

const XLM_VAULT = deployment.contracts.vaults[0]!.address;
const misses: string[] = [];

test.beforeEach(async ({ page }) => {
  await useRecordedRpc(page, misses);
});
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: "ignoreErrors" });
  save();
  expect(misses, `RPC calls missing from e2e/fixtures/rpc.json; re-record with E2E_RPC=record`).toEqual([]);
});

test("home explains itself without a wallet and shows live demo numbers", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("testnet-banner")).toContainText("Testnet, unaudited");
  await expect(page.getByRole("heading", { level: 1 })).toContainText("Vaults you can read");
  await expect(page.getByTestId("demo-stats")).toContainText("XLM");
  await expect(page.getByTestId("demo-stats").getByText("Total assets")).toBeVisible();
  await expect(page.getByRole("link", { name: deployment.transactions.smoke_redeem.slice(0, 5), exact: false })).toHaveAttribute("href", new RegExp(deployment.transactions.smoke_redeem));
});

test("vault list shows the deployed vaults", async ({ page }) => {
  await page.goto("/vaults");
  const list = page.getByTestId("vault-list");
  await expect(list).toContainText("VaultKit Demo XLM");
  await expect(list).toContainText("VaultKit Demo USDC");
  await list.getByText("VaultKit Demo XLM").click();
  await expect(page).toHaveURL(new RegExp(XLM_VAULT));
});

test("vault page shows price, allocation, strategy, powers and activity", async ({ page }) => {
  await page.goto(`/vaults/${XLM_VAULT}`);
  await expect(page.getByTestId("vault-name")).toHaveText("VaultKit Demo XLM");
  await expect(page.getByTestId("share-price")).toHaveText(/^\d+\.\d+$/);
  await expect(page.getByText("Idle in the vault")).toBeVisible();
  await expect(page.getByText("Stream strategy")).toBeVisible();
  await expect(page.getByText(/paid by the sponsor/)).toBeVisible();
  await expect(page.getByRole("img", { name: /Share price in XLM/ })).toBeVisible();
  await expect(page.getByText(/pause withdrawals/).first()).toBeVisible();
  await expect(page.getByTestId("activity-coverage")).toContainText("about a week");
  await expect(page.locator("#activity")).toContainText("deposited");
  await expect(page.getByText("Connect a testnet wallet to deposit or withdraw.")).toBeVisible();
});

test("an invalid vault address shows a clear error", async ({ page }) => {
  await page.goto("/vaults/not-a-vault");
  await expect(page.getByRole("alert").filter({ hasText: "Not a vault address" })).toBeVisible();
});

test("checker reports on the demo vault and says it is not an audit", async ({ page }) => {
  await page.goto(`/check?vault=${XLM_VAULT}`);
  const report = page.getByTestId("check-report");
  await expect(report).toContainText("No failed checks", { timeout: 45_000 });
  await expect(report).toContainText("not a security audit");
  await expect(report).toContainText("SEP-56 deposit");
  await expect(report).toContainText("Rounding favours the vault");
});

test("checker rejects an account address without calling the network", async ({ page }) => {
  await page.goto("/check");
  await page.getByLabel("Vault contract address").fill(deployment.accounts.deployer);
  await page.getByRole("button", { name: "Run checks" }).click();
  await expect(page.getByRole("alert").filter({ hasText: "Vault addresses start with C" })).toBeVisible();
});

test("create wizard validates each step and explains risks", async ({ page }) => {
  await page.goto("/create");
  await expect(page.getByText("Step 1: Asset")).toBeVisible();
  await page.getByRole("button", { name: "Next" }).click();
  await expect(page.getByText("Step 2: Name")).toBeVisible();
  const next = page.getByRole("button", { name: "Next" });
  await expect(next).toBeDisabled();
  await page.getByLabel("Vault name").fill("Test vault");
  await page.getByLabel("Share symbol").fill("has space");
  await expect(page.getByText("No spaces.")).toBeVisible();
  await page.getByLabel("Share symbol").fill("vkTEST");
  await next.click();
  await expect(page.getByText(/donate about 1,000 times/)).toBeVisible();
  await page.getByLabel(/Deposit cap/).fill("-5");
  await expect(next).toBeDisabled();
  await page.getByLabel(/Deposit cap/).fill("5000");
  await next.click();
  await expect(page.getByText(/Yield comes only from what the sponsor puts in/)).toBeVisible();
  await next.click();
  await expect(page.getByText("5,000 XLM")).toBeVisible();
  await expect(page.locator("form").getByRole("button", { name: "Connect wallet" })).toBeVisible();
});

test("docs list the deployed addresses", async ({ page }) => {
  await page.goto("/docs");
  await expect(page.getByText(deployment.contracts.factory)).toBeVisible();
  await expect(page.getByText(XLM_VAULT).first()).toBeVisible();
});

test("portfolio asks for a wallet", async ({ page }) => {
  await page.goto("/portfolio");
  await expect(page.getByText("Connect a testnet wallet to see your positions.")).toBeVisible();
});

test("keyboard users can skip to content and reach navigation", async ({ page }) => {
  await page.goto("/");
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#main$/);
  await page.goto("/");
  // Skip link, logo, then the first navigation link.
  for (let i = 0; i < 3; i++) await page.keyboard.press("Tab");
  await expect(page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Vaults" })).toBeFocused();
});
