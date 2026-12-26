// Frontend-only checks. The IPC adapter is a fixture, never shipped with the app.
import { chromium } from "playwright-core";
import { preview } from "vite";
import assert from "node:assert/strict";
const server = await preview({ preview: { host: "127.0.0.1", port: 0 } });
const browser = await chromium.launch({
  channel: process.env.BROWSER_CHANNEL || "chrome",
  headless: true,
});
try {
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.__TAURI_INTERNALS__ = {
      invoke: async (_, { message }) => {
        const { id, cmd } = message;
        if (cmd === "history") return { v: 1, id, ok: true, data: [] };
        if (cmd === "pick_image")
          return {
            v: 1,
            id,
            ok: true,
            data: {
              id: 1,
              name: "linux.img",
              format: "Ext4",
              size: 33554432,
              sector: 512,
            },
          };
        throw Error("Unexpected test IPC " + cmd);
      },
    };
  });
  await page.goto(server.resolvedUrls.local[0]);
  await page.locator("h1").waitFor();
  await page.evaluate(() => document.fonts.ready);
  for (const width of [1180, 820, 580, 390, 320]) {
    await page.setViewportSize({ width, height: 800 });
    assert.equal(
      await page.evaluate(() => document.documentElement.scrollWidth),
      width,
    );
    if (process.env.SCREENSHOTS)
      await page.screenshot({
        path: process.env.SCREENSHOTS + "/home-" + width + ".png",
        fullPage: true,
      });
  }
  await page.setViewportSize({ width: 1180, height: 800 });
  const button = (name) => page.getByRole("button", { name, exact: true });
  await button("Gérer un support").focus();
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { name: "Gérer un support" }).waitFor();
  await button("Ouvrir une image RAW").click();
  await page.getByText(/volume Linux EXT4/).waitFor();
  await button("English").click();
  await page.getByText(/Linux EXT4 volume/).waitFor();
  await button("Erase").click();
  await button("Open RAW image").click();
  const confirm = button("Simulate confirmation");
  assert.equal(await confirm.isDisabled(), true);
  await page.getByRole("textbox").fill("EFFACER linux.img");
  await confirm.click();
  await page.getByText(/no bytes erased/).waitFor();
  console.log(
    "5 widths, keyboard activation, EXT4 advice, language switch, simulation gate passed",
  );
} finally {
  await browser.close();
  await server.close();
}
