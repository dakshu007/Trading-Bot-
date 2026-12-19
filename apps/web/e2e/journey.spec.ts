import { expect, test } from "@playwright/test";

const H = { authorization: "Bearer dev-local-token" };

test("UX-02 + vertical slice: prompt → proposal → save → backtest → results", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/studio");
  await page.getByTestId("assistant-input").fill("Find unusually active tokens with decent liquidity, use 1 SOL per trade, 5% stop loss and 10% take profit");
  await page.getByTestId("assistant-send").click();
  const accept = page.getByTestId("accept-proposal");
  await expect(accept).toBeEnabled();
  await expect(page.getByText(/Mock model/i).first()).toBeVisible();
  await accept.click();
  await expect(page.getByTestId("draft-status")).toContainText(/Unsaved/);
  const confirm = page.getByTestId("confirm-assumptions");
  if (await confirm.count()) await confirm.check();
  await page.getByTestId("save-version").click();
  await expect(page.getByTestId("draft-status")).toContainText("Saved · v1");
  await page.getByTestId("run-backtest").click();
  await expect(page).toHaveURL(/\/backtests\/bt_/);
  await expect(page.getByText(/Synthetic demo data/i).first()).toBeVisible();
  await expect(page.getByText(/Net P&L/i).first()).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(/Closed trades/i).first()).toBeVisible();
  expect(errors).toEqual([]);
});

test("UX-03: unsupported request is refused, nothing is fabricated", async ({ page }) => {
  await page.goto("/studio");
  await page.getByTestId("assistant-input").fill("Buy tokens when whales on twitter are bullish, with 10x leverage");
  await page.getByTestId("assistant-send").click();
  await expect(page.getByText(/not supported|isn.t supported|unsupported|can.t/i).first()).toBeVisible();
  await expect(page.getByTestId("accept-proposal")).toHaveCount(0);
});

test("SIM-03/SIM-04: demo paper session is labelled and controllable", async ({ page, request }) => {
  const tpl = await (await request.get("/api/v1/templates", { headers: H })).json();
  const s = await (await request.post("/api/v1/strategies", { headers: H, data: { doc: tpl.templates[1].doc, source: "template" } })).json();
  const ps = await (await request.post("/api/v1/paper/sessions", { headers: H, data: { strategyId: s.strategy.id, version: 1, speed: 600 } })).json();
  await page.goto(`/paper/${ps.session.id}`);
  await expect(page.getByText(/Demo replay/i).first()).toBeVisible();
  await expect(page.getByText(/^Live paper$/i)).toHaveCount(0);
  await page.getByRole("button", { name: /Pause entries/i }).click();
  await expect(page.getByRole("button", { name: /Resume/i })).toBeVisible();
  const st = await (await request.get(`/api/v1/paper/sessions/${ps.session.id}`, { headers: H })).json();
  expect(st.session.stop.entriesPaused).toBe(true);
  expect(st.session.account.virtual).toBe(true);
});

test("markets: token safety is never 'Safe' @mobile", async ({ page }) => {
  await page.goto("/markets");
  await expect(page.getByText(/^Unknown$/).locator("visible=true").first()).toBeVisible();
  await expect(page.getByText(/^Safe$/)).toHaveCount(0);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(1);
});

for (const path of ["/markets", "/backtests", "/paper", "/optimize", "/deployments", "/portfolio", "/trades", "/operations", "/model-lab", "/settings"]) {
  test(`UX-05: ${path} renders without errors @mobile`, async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(path);
    await expect(page.getByRole("heading", { level: 1 }).first()).toBeVisible();
    await expect(page.getByTestId("emergency-stop")).toBeVisible();
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow).toBeLessThanOrEqual(1);
    expect(errors).toEqual([]);
  });
}

test("integrations are off by default: live pages show an honest unavailable state", async ({ page, request }) => {
  const providers = await (await request.get("/api/v1/providers", { headers: H })).json();
  expect(providers.marketData.configured).toBe(false);
  await page.goto("/markets/live");
  await expect(page.getByText(/Live market data is off/)).toBeVisible();
  // Choosing "Live paper" must not submit the session form (it used to, as a default submit button).
  const posts: string[] = [];
  page.on("request", (r) => { if (r.method() === "POST" && r.url().includes("/paper/sessions")) posts.push(r.url()); });
  await page.goto("/paper");
  await page.getByRole("radio", { name: /Live paper/ }).click();
  await expect(page.getByTestId("paper-start")).toBeDisabled();
  expect(posts).toHaveLength(0);
});

test("settings: integrations editor is honest and refuses a keyed source without a key", async ({ page }) => {
  await page.goto("/settings");
  const editor = page.getByTestId("integrations-editor");
  await expect(editor).toBeVisible();
  for (const id of ["switch-market", "switch-rpc", "switch-signer"]) await expect(page.getByTestId(id)).toHaveAttribute("aria-checked", "false");
  await expect(page.getByTestId("integrations-save")).toBeDisabled();
  await page.getByTestId("switch-market").click();
  await page.getByRole("radio", { name: "Demo key" }).click();
  await expect(page.getByTestId("market-key")).toHaveAttribute("type", "password");
  await expect(page.getByTestId("integrations-save")).toBeDisabled();
  await expect(editor.getByText(/Paste an API key/)).toBeVisible();
  await expect(editor.getByText(/Real-money execution: disabled/)).toBeVisible();
  await expect(page.getByText(/not built yet/).first()).toBeVisible();
});
