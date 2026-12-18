import { expect, test } from "@playwright/test";

test("UX-01: landing loads, demo label visible, CTA opens the studio @mobile", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toContainText("rules you can test");
  await expect(page.getByText(/real trading off/i).locator("visible=true").first()).toBeVisible();
  await expect(page.getByText(/No API key, wallet or deposit required/i)).toBeVisible();
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(1);
  await page.getByRole("link", { name: /Build a strategy/i }).first().click();
  await expect(page).toHaveURL(/\/studio/);
  expect(errors).toEqual([]);
});

test("RISK-02 (UI): workspace emergency stop engages and releases", async ({ page }) => {
  await page.goto("/operations");
  const btn = page.getByTestId("emergency-stop");
  await expect(btn).toHaveAttribute("aria-pressed", "false");
  await btn.click();
  await page.getByTestId("emergency-confirm").click();
  await expect(btn).toHaveAttribute("aria-pressed", "true");
  await expect(btn).toContainText(/Emergency stop ON/i);
  // durable server state
  const state = await page.request.get("/api/v1/workspace/emergency-stop", { headers: { authorization: "Bearer dev-local-token" } });
  expect((await state.json()).emergencyStop).toBe(true);
  await btn.click();
  await page.getByTestId("emergency-confirm").click();
  await expect(btn).toHaveAttribute("aria-pressed", "false");
});

test("SEC-04 (API via web proxy): live activation is refused", async ({ request }) => {
  const h = { authorization: "Bearer dev-local-token" };
  const tpl = await (await request.get("/api/v1/templates", { headers: h })).json();
  const s = await (await request.post("/api/v1/strategies", { headers: h, data: { doc: tpl.templates[0].doc } })).json();
  const d = await (await request.post("/api/v1/deployments/rehearse", { headers: h, data: { strategyId: s.strategy.id, version: 1, budgetSol: "1", acknowledgeLosses: true } })).json();
  const r = await request.post(`/api/v1/deployments/${d.deployment.id}/activate`, { headers: h, data: {} });
  expect(r.status()).toBe(403);
  expect((await r.json()).error.code).toBe("live_trading_disabled");
});
