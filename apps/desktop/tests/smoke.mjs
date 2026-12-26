// SPDX-License-Identifier: GPL-3.0-or-later
// Starts the built application (Windows) and checks that the real IPC answers.
// usage: node tests/smoke.mjs <monthe-recovery.exe>   Read-only commands only.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { chromium } from "playwright-core";

const app = spawn(process.argv[2], {
  env: {
    ...process.env,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333",
  },
});
let exited;
app.on("exit", (code) => (exited = code));
try {
  let browser;
  for (let i = 0; !browser && i < 60; i++) {
    assert.equal(exited, undefined, "application stopped: " + exited);
    browser = await chromium
      .connectOverCDP("http://127.0.0.1:9333")
      .catch(() => new Promise((r) => setTimeout(r, 500)));
  }
  const page = browser.contexts()[0].pages()[0];
  await page.getByRole("heading").first().waitFor();
  const result = await page.evaluate(async () => {
    const { invoke, transformCallback } = window.__TAURI_INTERNALS__;
    const call = (cmd, params) =>
      invoke("request", { message: { v: 1, id: 1, cmd, params } });
    return {
      settings: await call("get_settings"),
      history: await call("history"),
      devices: await call("list_devices"),
      unknown: await call("preview", { source_id: 999, job_id: 1, id: 1 }),
      listen: await invoke("plugin:event|listen", {
        event: "progress",
        target: { kind: "Any" },
        handler: transformCallback(() => {}),
      }),
    };
  });
  assert.equal(result.settings.ok, true);
  assert.equal(result.settings.data.simulation_effacement, true);
  assert.equal(result.history.ok, true);
  assert.equal(result.devices.ok, true);
  assert.equal(result.unknown.ok, false);
  assert.ok(result.unknown.error.action_fr);
  assert.equal(typeof result.listen, "number");
  assert.equal(await page.locator('[role="alert"]').count(), 0);
  await page.screenshot({ path: process.argv[3] ?? "smoke.png" });
  console.log(
    "real IPC: settings, history, devices, typed error, events passed",
  );
  await browser.close();
} finally {
  app.kill();
}
