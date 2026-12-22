import { expect, test } from "@playwright/test";
import deployment from "../../../deployments/testnet.json" with { type: "json" };
import { save, useRecordedRpc } from "./rpc";

const misses: string[] = [];
test.beforeEach(async ({ page }) => {
  await useRecordedRpc(page, misses);
});
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: "ignoreErrors" });
  save();
  expect(misses).toEqual([]);
});

test("menu works on a phone and the vault page fits the screen", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Menu" }).click();
  await page.locator("#mobile-nav").getByRole("link", { name: "Vaults" }).click();
  await expect(page.getByTestId("vault-list")).toBeVisible();
  await page.goto(`/vaults/${deployment.contracts.vaults[0]!.address}`);
  await expect(page.getByTestId("share-price")).toBeVisible();
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});
