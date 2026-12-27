// SPDX-License-Identifier: GPL-3.0-or-later
// Documentation captures of the real application on a synthetic image (Windows).
// usage: node tests/capture.mjs <monthe-recovery.exe> <image.img> <output folder>
// Refuses to run when a history already exists, and removes what it created.
import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { promisify } from "node:util";
import { chromium } from "playwright-core";

const [exe, image, out] = process.argv.slice(2);
const app = spawn(exe, {
  env: {
    ...process.env,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9334",
  },
});
let browser;
let clean = false;
let page;
const call = (cmd, params) =>
  page.evaluate(
    ([cmd, params]) =>
      window.__TAURI_INTERNALS__.invoke("request", {
        message: { v: 1, id: 1, cmd, params },
      }),
    [cmd, params],
  );
try {
  for (let i = 0; !browser && i < 60; i++)
    browser = await chromium
      .connectOverCDP("http://127.0.0.1:9334")
      .catch(() => new Promise((r) => setTimeout(r, 500)));
  page = browser.contexts()[0].pages()[0];
  await page.getByRole("heading").first().waitFor();
  const history = await call("history");
  assert.equal(history.data.length, 0, "a history exists: not touching it");
  clean = true;
  await page.evaluate(() => localStorage.removeItem("lang"));

  const button = (name) =>
    page.getByRole("button", { name, exact: true }).first();
  const shot = async (lang, name) => {
    await page.waitForTimeout(400);
    // The drive list shows this computer's hardware: masked in published captures.
    await page.screenshot({
      path: resolve(out, lang, name + ".png"),
      mask: process.env.SHOW_DRIVES ? [] : [page.locator(".drives ul")],
      maskColor: "#c4cfdf",
    });
  };
  // French then English version of the screen currently shown.
  const both = async (name) => {
    await shot("fr", name);
    await button("English").click();
    await shot("en", name);
    await button("Français").click();
  };
  await mkdir(resolve(out, "fr"), { recursive: true });
  await mkdir(resolve(out, "en"), { recursive: true });

  if (await button("Suivant").isVisible()) {
    await shot("fr", "01-first-run");
    for (let i = 0; i < 9; i++) await button("Suivant").click();
    await shot("fr", "02-first-run-end");
    await button("Ouvrir l’application").click();
  }
  await button("Accueil").waitFor();
  await page.locator(".drives li").first().waitFor();
  await both("03-home");

  await button("Récupérer").click();
  const picked = promisify(execFile)("powershell", [
    "-NoProfile",
    "-ExecutionPolicy",
    "Bypass",
    "-File",
    resolve(import.meta.dirname, "../../../scripts/pick_file.ps1"),
    String(app.pid),
    resolve(image),
  ]);
  await button("Ouvrir une image RAW").click();
  await picked;
  await button("Analyse rapide").waitFor();
  await both("04-source");
  const types = page.getByText("Types recherchés par l’analyse profonde");
  await types.click();
  await shot("fr", "13-types");
  await types.click();
  await button("English").click();
  await page.getByText("Deep scan file types").click();
  await shot("en", "13-types");
  await page.getByText("Deep scan file types").click();
  await button("Français").click();

  await button("Analyse rapide").click();
  await page.getByText("workshop.png").waitFor();
  await both("05-results");
  await page.locator(".filelist .line:not(.head)").first().click();
  await page.locator("section.preview").waitFor();
  await page.locator("section.preview").scrollIntoViewIfNeeded();
  await both("06-preview");

  for (const [name, fr] of [
    ["07-manage", "Gérer un support"],
    ["08-erase", "Effacer"],
    ["09-sessions", "Sessions"],
    ["12-settings", "Réglages"],
    ["10-about", "À propos"],
  ]) {
    await button(fr).click();
    await both(name);
    if (name === "07-manage") {
      await page.getByText("Formater un support amovible").click();
      await shot("fr", "14-format");
      await button("English").click();
      const title = page.getByText("Format a removable drive");
      // The section stays open across the language switch, or is opened again.
      if (!(await page.getByLabel("Drive to format").isVisible()))
        await title.click();
      await shot("en", "14-format");
      await button("Français").click();
    }
  }
  await button("Accueil").click();
  await page.emulateMedia({ colorScheme: "dark" });
  await shot("fr", "11-home-dark");
  console.log("captures written to " + out);
} catch (error) {
  await page?.screenshot({ path: resolve(out, "failure.png") }).catch(() => {});
  throw error;
} finally {
  if (clean) await call("delete_all").catch((e) => console.error(e.message));
  await browser?.close().catch(() => {});
  app.kill();
}
