// SPDX-License-Identifier: GPL-3.0-or-later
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
  page.setDefaultTimeout(15000);
  await page.addInitScript(() => {
    window.historyCalls = 0;
    window.checks = 0;
    window.installs = 0;
    window.sent = [];
    window.saved = undefined;
    const callbacks = [];
    window.__TAURI_INTERNALS__ = {
      transformCallback: (fn) => callbacks.push(fn),
      unregisterCallback: () => {},
      invoke: async (name, args) => {
        if (name.startsWith("plugin:event")) {
          if (args.event === "sessions-changed")
            window.sessionChange = callbacks[args.handler - 1];
          return 1;
        }
        const { id, cmd } = args.message;
        if (cmd === "update_check") {
          window.checks++;
          return {
            v: 1,
            id,
            ok: true,
            data: {
              available: true,
              update_available: true,
              version: "9.0.0",
              notes: "Test release",
              mandatory: false,
              verified: true,
              name: "setup.exe",
              size: 7000000,
            },
          };
        }
        if (cmd === "update_download")
          return { v: 1, id, ok: true, data: null };
        if (cmd === "update_install") {
          window.installs++;
          return { v: 1, id, ok: true, data: null };
        }
        if (cmd.startsWith("donate_") || cmd.startsWith("support_")) {
          window.sent.push(args.message);
          if (cmd === "support_attach" || cmd === "support_files") {
            window.files =
              cmd === "support_attach"
                ? [{ id: 7, name: "error.log", size: 120 }]
                : args.message.params?.remove
                  ? []
                  : (window.files ?? []);
            return { v: 1, id, ok: true, data: window.files };
          }
          const data = {
            donate_create: { state: "en_cours", opened: true },
            donate_status: { state: "recu" },
            support_diagnostics: "Monthe Recovery test diagnostics",
            support_send: { reference: "SUP-1", status: "open" },
          }[cmd];
          return { v: 1, id, ok: true, data };
        }
        if (cmd === "history") window.historyCalls++;
        if (cmd === "disk_health")
          return { v: 1, id, ok: true, data: "healthy" };
        if (cmd === "list_devices")
          return {
            v: 1,
            id,
            ok: true,
            data: [
              {
                id: "1",
                model: "SanDisk Ultra",
                bus: "USB",
                bytes: 62914560000,
                sector: 512,
                system: false,
                volumes: [
                  {
                    partition: "1",
                    label: "PHOTOS",
                    fs: "exFAT",
                    size: 62912462848,
                    free: 12912462848,
                    mounts: ["D:\\"],
                  },
                ],
              },
            ],
          };
        if (cmd === "format_options")
          return {
            v: 1,
            id,
            ok: true,
            data: [
              {
                disk: "1",
                model: "SanDisk Ultra",
                serial: "A1",
                bytes: 62914560000,
                refusal: null,
                help: null,
                filesystems: ["exfat", "fat32", "ntfs"],
              },
            ],
          };
        if (cmd === "format_drive") {
          window.formatted = args.message.params;
          return { v: 1, id, ok: true, data: null };
        }
        if (cmd === "probe")
          return {
            v: 1,
            id,
            ok: false,
            error: { code: "ACCESS_DENIED" },
          };
        if (cmd === "unlock" && window.refuse)
          return {
            v: 1,
            id,
            ok: false,
            error: {
              code: "ELEVATION_REFUSED",
              message_fr: "Demande refusée.",
              action_fr: "Réessayez.",
              access_fr: "Lecture du disque physique.",
              native: 1223,
            },
          };
        if (cmd === "unlock") {
          window.unlocked = args.message.params.disk;
          return {
            v: 1,
            id,
            ok: true,
            data: {
              id: 2,
              name: "SanDisk Ultra (D:)",
              format: "Exfat",
              size: 62914560000,
              sector: 512,
            },
          };
        }
        if (cmd === "history")
          return { v: 1, id, ok: true, data: window.jobs || [] };
        if (cmd === "start_scan") {
          window.scan = args.message.params;
          window.jobs = [
            {
              id: 7,
              mode: "deep",
              state: "done",
              offset: 100,
              size: 100,
              count: 1,
              created: "2026-01-01T00:00:00Z",
            },
          ];
          return { v: 1, id, ok: true, data: 7 };
        }
        if (cmd === "preview")
          return {
            v: 1,
            id,
            ok: true,
            data: { kind: "text", data: "contenu", mime: "", truncated: false },
          };
        if (cmd === "summary")
          return { v: 1, id, ok: true, data: [["png", 1, 2048]] };
        if (cmd === "list_candidates") {
          window.query = args.message.params;
          if (window.many) {
            const { after, limit } = args.message.params;
            return {
              v: 1,
              id,
              ok: true,
              data: Array.from(
                { length: Math.max(0, Math.min(limit, 10000 - after)) },
                (_, i) => ({
                  id: after + i + 1,
                  name: `photos/file_${after + i + 1}.png`,
                  size: 1024,
                  status: "valid",
                  reason: "structure",
                  deleted: false,
                  copies: 1,
                }),
              ),
            };
          }
          return {
            v: 1,
            id,
            ok: true,
            data: [
              {
                id: 1,
                name: "file_0.png",
                size: 2048,
                status: "valid",
                reason: "structure",
                deleted: false,
                copies: 1,
              },
            ],
          };
        }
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
              diagnosis: {
                state: "readable",
                table: "none",
                advice_fr: "Ne formatez pas ce support.",
                advice_en: "Do not format this drive.",
                volumes: [
                  {
                    start: 0,
                    bytes: 33554432,
                    format: "Ext4",
                    state: "readable",
                    files: 3,
                    truncated: false,
                    detail: null,
                  },
                ],
              },
            },
          };
        if (cmd === "get_settings")
          return {
            v: 1,
            id,
            ok: true,
            data: {
              version: 1,
              langue: "fr",
              memoire_max_mio: 512,
              masquer_chemins: true,
              conserver_journaux_jours: 30,
              simulation_effacement: true,
              resource_mode: "eco",
              onboarding_version: 0,
            },
          };
        if (cmd === "save_settings") {
          window.saved = args.message.params.settings;
          return { v: 1, id, ok: true, data: null };
        }
        if (cmd === "diagnostics")
          return { v: 1, id, ok: true, data: { version: "9.9.9" } };
        if (cmd === "request_erase_plan")
          return {
            v: 1,
            id,
            ok: true,
            data: {
              method: "Zéros",
              limits: ["Limite"],
              phrase: "EFFACER linux.img",
              identity: { model: "linux.img", serial: null, size: 33554432 },
              refusals: [],
            },
          };
        throw Error("Unexpected test IPC " + cmd);
      },
    };
  });
  await page.goto(server.resolvedUrls.local[0]);
  await page.locator("h1").waitFor();
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(() => window.historyCalls === 1);
  // First run: ten steps, then the preference is saved and the guide closes.
  const next = page.getByRole("button", { name: "Suivant", exact: true });
  for (let step = 1; step < 10; step++) {
    await page.getByText(`Étape ${step} / 10`).waitFor();
    await next.click();
  }
  await page.getByRole("button", { name: "Ouvrir l’application" }).click();
  await page.getByRole("button", { name: "Accueil", exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.saved.onboarding_version), 1);
  await page.waitForTimeout(1700);
  assert.equal(await page.evaluate(() => window.historyCalls), 1);
  await page.evaluate(() => window.sessionChange({ payload: 42 }));
  await page.waitForFunction(() => window.historyCalls === 2);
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
  // A refused permission is explained and can be tried again.
  await page.setViewportSize({ width: 1180, height: 800 });
  await page.evaluate(() => (window.refuse = true));
  await page
    .getByRole("button", {
      name: "Retrouver des fichiers : SanDisk Ultra (D:)",
    })
    .click();
  await page.getByText("Demande refusée.").waitFor();
  await page.getByText("Ouvrir un support").waitFor();
  await page.getByText("Lecture du disque physique.").waitFor();
  await page.evaluate(() => (window.refuse = false));
  await page.getByRole("button", { name: "Réessayer" }).click();
  await page.getByRole("heading", { name: "SanDisk Ultra (D:)" }).waitFor();
  await page.getByRole("button", { name: "Accueil", exact: true }).click();
  // A refused drive asks for permission and opens, without a second button.
  await page.setViewportSize({ width: 1180, height: 800 });
  await page.getByText("SanDisk Ultra (D:)").waitFor();
  await page
    .getByRole("button", {
      name: "Retrouver des fichiers : SanDisk Ultra (D:)",
    })
    .click();
  await page.getByRole("heading", { name: "SanDisk Ultra (D:)" }).waitFor();
  assert.equal(await page.evaluate(() => window.unlocked), "1");
  await page.getByRole("button", { name: "Accueil", exact: true }).click();
  const button = (name) =>
    page.getByRole("button", { name, exact: true }).first();
  await button("Gérer un support").focus();
  await page.keyboard.press("Enter");
  await page.getByRole("heading", { name: "Gérer un support" }).waitFor();
  await button("Ouvrir une image RAW").click();
  await page.getByText(/volume Linux EXT4/).waitFor();
  for (const width of [580, 320]) {
    await page.setViewportSize({ width, height: 800 });
    assert.equal(
      await page.evaluate(() => document.documentElement.scrollWidth),
      width,
    );
  }
  await page.setViewportSize({ width: 1180, height: 800 });
  // Every control has an accessible name (UX-02).
  assert.deepEqual(
    await page.evaluate(() =>
      [...document.querySelectorAll("button,input,select")]
        .filter(
          (e) =>
            !e.textContent.trim() &&
            !e.getAttribute("aria-label") &&
            !e.labels?.length,
        )
        .map((e) => e.outerHTML),
    ),
    [],
  );
  await button("À propos").click();
  await page.getByRole("heading", { name: "Monthe Recovery 9.9.9" }).waitFor();
  await page.getByText("Licence GPL (anglais)").click();
  await page.getByText(/GNU GENERAL PUBLIC LICENSE/).waitFor();
  await button("Gérer un support").click();
  await button("Ouvrir une image RAW").click();
  await button("English").click();
  await page.getByText(/Linux EXT4 volume/).waitFor();
  await button("Erase").click();
  await button("Open RAW image").click();
  const confirm = button("Simulate confirmation");
  assert.equal(await confirm.isDisabled(), true);
  await page.getByRole("textbox").fill("EFFACER linux.img");
  await confirm.click();
  await page.getByText(/no bytes erased/).waitFor();
  // Real formatting: pick the key, type the phrase, then confirm a second time.
  await button("Manage storage").click();
  await page.getByText("Format a removable drive").click();
  await page.getByLabel("Drive to format").selectOption("1");
  await page.getByLabel("Volume label").fill("sample");
  const go = button("Format…");
  assert.equal(await go.isDisabled(), true);
  await page.getByLabel(/Type the phrase/).fill("FORMATER SAMPLE");
  await go.click();
  assert.equal(await page.evaluate(() => window.formatted), undefined);
  await button("Yes, format this drive").click();
  await page.getByText("Drive formatted.").waitFor();
  assert.deepEqual(await page.evaluate(() => window.formatted), {
    disk: "1",
    filesystem: "exfat",
    label: "SAMPLE",
    phrase: "FORMATER SAMPLE",
    expect: { model: "SanDisk Ultra", serial: "A1", bytes: 62914560000 },
  });
  // Deep scan limited to one family, then sort, select all and size the export.
  await page.getByRole("button", { name: "Recover", exact: true }).click();
  await button("Open RAW image").click();
  await page.getByText(/Deep scan file types/).click();
  await page.getByLabel("PNG", { exact: true }).check();
  await button("Deep scan").click();
  await page.getByText("file_0.png").waitFor();
  assert.deepEqual(await page.evaluate(() => window.scan.types), ["png"]);
  await page.getByLabel("Sort by").selectOption("size");
  await page.waitForFunction(() => window.query.sort === "size");
  await button("Select all").click();
  await page.getByText(/1 selected, 2/).waitFor();
  for (const width of [580, 320]) {
    await page.setViewportSize({ width, height: 800 });
    assert.equal(
      await page.evaluate(() => document.documentElement.scrollWidth),
      width,
    );
  }
  // Three panes: thousands of rows, few elements; keyboard selection and resizing.
  await page.setViewportSize({ width: 1400, height: 900 });
  await page.evaluate(() => (window.many = true));
  await button("None").click();
  await page.getByLabel("Sort by").selectOption("name");
  const list = page.getByRole("grid", { name: "Files found" });
  await page.getByText("file_1.png").waitFor();
  for (let i = 0; i < 4; i++) {
    await list.evaluate((e) => (e.scrollTop = e.scrollHeight));
    await page.waitForFunction(
      (after) => window.query.after === after,
      500 * (i + 1),
    );
    await page.waitForTimeout(100);
  }
  assert.ok((await list.getByRole("row").count()) < 60);
  await list.evaluate((e) => (e.scrollTop = 0));
  await page.getByText("file_1.png").click();
  await page.getByRole("heading", { name: "file_1.png" }).waitFor();
  await page.getByText("contenu").waitFor();
  await list.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  await page.getByLabel("photos/file_4.png").click({ modifiers: ["Shift"] });
  await page.getByText(/3 selected, 3/).waitFor();
  const edge = page.getByRole("separator", { name: "Filter width" });
  const before = Number(await edge.getAttribute("aria-valuenow"));
  await edge.focus();
  await page.keyboard.press("ArrowRight");
  assert.equal(Number(await edge.getAttribute("aria-valuenow")), before + 16);
  await page.getByRole("button", { name: "Deleted only" }).click();
  await page.waitForFunction(() => window.query.deleted === true);
  if (process.env.SCREENSHOTS)
    await page.screenshot({ path: process.env.SCREENSHOTS + "/explorer.png" });
  // Portal checks are opt-in; the engine does the network work and verification.
  assert.equal(await page.evaluate(() => window.checks), 0);
  await page
    .getByText("Updates and support, ETS MONTHE NETWORK", { exact: true })
    .click();
  await button("Check for updates").click();
  await page.getByText("Update available: 9.0.0", { exact: true }).waitFor();
  await page.getByText(/Signature verified/).waitFor();
  assert.equal(await page.evaluate(() => window.checks), 1);
  await button("Download").click();
  await button("Install…").waitFor();
  // Nothing installs without the person's agreement.
  page.once("dialog", (dialog) => dialog.dismiss());
  await button("Install…").click();
  assert.equal(await page.evaluate(() => window.installs), 0);
  page.once("dialog", (dialog) => dialog.accept());
  await button("Install…").click();
  await page.waitForFunction(() => window.installs === 1);
  const automatic = page.getByLabel(
    "Check automatically (at start, then every 6 hours)",
  );
  await automatic.check();
  await page.waitForFunction(
    () => localStorage.getItem("montherecovery-official-updates") === "yes",
  );
  await automatic.uncheck();
  // Donation and support send nothing before the person asks.
  await page
    .getByRole("button", { name: "Help and donate", exact: true })
    .click();
  // Opening the page only asks the engine for the list of picked files.
  await page.waitForFunction(() => window.sent.length === 1);
  await page.evaluate(() => (window.sent = []));
  await button("Continue to payment").click();
  await page.getByText(/Payment pending/).waitFor();
  await button("Continue to payment").click();
  await page.waitForFunction(() => window.sent.length === 2);
  await button("Check the donation status").click();
  await page.getByText(/Donation received/).waitFor();
  const [first, retry] = await page.evaluate(() => window.sent);
  assert.equal(first.params.id, retry.params.id);
  assert.match(first.params.id, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab]/);
  assert.equal(first.params.amount, 1000);
  assert.equal(first.params.country, "CM");
  await page.getByLabel("Your email address").fill("someone@example.org");
  await page.getByLabel("Subject").fill("Test subject");
  await page.getByLabel("Message").fill("A message long enough.");
  await page.getByLabel(/Attach technical information/).check();
  await page.getByText("Monthe Recovery test diagnostics").waitFor();
  await button("Add a file…").click();
  await page.getByText("error.log,").waitFor();
  await button("Send").click();
  await page.getByText(/Reference : SUP-1/).waitFor();
  const ticket = await page.evaluate(() => window.sent.at(-1));
  assert.equal(ticket.params.diagnostics, "Monthe Recovery test diagnostics");
  assert.deepEqual(ticket.params.attachments, [7]);
  for (const width of [1180, 820, 580, 390, 320]) {
    await page.setViewportSize({ width, height: 800 });
    assert.equal(
      await page.evaluate(() => document.documentElement.scrollWidth),
      width,
    );
  }
  if (process.env.SCREENSHOTS)
    await page.screenshot({
      path: process.env.SCREENSHOTS + "/official-portal.png",
    });
  console.log(
    "explorer, 5 widths, keyboard activation, names, EXT4 advice, language switch, simulation gate passed",
  );
} finally {
  await browser.close();
  await server.close();
}
