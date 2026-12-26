// SPDX-License-Identifier: GPL-3.0-or-later
// Used by fixtures/measure.py. Wait for a visible window and a usable backend.
import { chromium } from "playwright-core";
const endpoint = "http://127.0.0.1:" + Number(process.argv[2]);
const deadline = Date.now() + 30000;
let browser;
while (!browser && Date.now() < deadline) {
  try {
    browser = await chromium.connectOverCDP(endpoint, { timeout: 2000 });
  } catch {
    await new Promise((resolve) => setTimeout(resolve, 30));
  }
}
if (!browser) throw Error("WebView2 startup timeout");
try {
  const context = browser.contexts()[0];
  const page = context.pages()[0] ?? (await context.waitForEvent("page"));
  await page.getByRole("heading").first().waitFor();
  const result = await page.evaluate(() =>
    window.__TAURI_INTERNALS__.invoke("request", {
      message: { v: 1, id: 1, cmd: "get_settings" },
    }),
  );
  if (!result.ok) throw Error("Settings unavailable");
  console.log("ready");
} finally {
  await browser.close();
}
