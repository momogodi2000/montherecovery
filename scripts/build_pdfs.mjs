// SPDX-License-Identifier: GPL-3.0-or-later
// Guides and legal documents as PDF (Markdown -> HTML -> PDF with the installed Chrome).
// usage: node scripts/build_pdfs.mjs      needs apps/desktop/node_modules and pypdf.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const require = createRequire(resolve(root, "apps/desktop/package.json"));
const { chromium } = require("playwright-core");
const version = JSON.parse(
  readFileSync(resolve(root, "apps/desktop/src-tauri/tauri.conf.json")),
).version;
const date = new Date().toISOString().slice(0, 10);

const escape = (s) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const inline = (s) =>
  escape(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\*([^*]+)\*/g, "<em>$1</em>")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_, text, link) =>
      /^(https?|mailto):/.test(link) ? `<a href="${link}">${text}</a>` : text,
    );

// The subset of Markdown the documents use: headings, lists, tables, fences, quotes.
function html(markdown) {
  const lines = markdown.replace(/\r/g, "").split("\n");
  const out = [];
  const cells = (l) =>
    l
      .replace(/^\||\|$/g, "")
      .split("|")
      .map((c) => c.trim());
  for (let i = 0; i < lines.length;) {
    const line = lines[i];
    let m;
    if (!line.trim()) i++;
    else if (/^(```|~~~~)/.test(line)) {
      const fence = line.slice(0, 3);
      const code = [];
      for (i++; i < lines.length && !lines[i].startsWith(fence); i++)
        code.push(lines[i]);
      i++;
      out.push(`<pre>${escape(code.join("\n"))}</pre>`);
    } else if ((m = line.match(/^(#{1,4}) (.*)/))) {
      out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`);
      i++;
    } else if (line.startsWith("|")) {
      const rows = [];
      while (lines[i]?.startsWith("|")) rows.push(cells(lines[i++]));
      const [head, , ...body] = rows;
      const row = (r, tag) =>
        `<tr>${r.map((c) => `<${tag}>${inline(c)}</${tag}>`).join("")}</tr>`;
      out.push(
        `<table><thead>${row(head, "th")}</thead><tbody>${body.map((r) => row(r, "td")).join("")}</tbody></table>`,
      );
    } else if (/^(\d+\.|-) /.test(line)) {
      const tag = line.startsWith("-") ? "ul" : "ol";
      const items = [];
      while (/^(\d+\.|-) /.test(lines[i] ?? ""))
        items.push(`<li>${inline(lines[i++].replace(/^(\d+\.|-) /, ""))}</li>`);
      out.push(`<${tag}>${items.join("")}</${tag}>`);
    } else if (line.startsWith("> ")) {
      out.push(`<blockquote>${inline(line.slice(2))}</blockquote>`);
      i++;
    } else {
      const text = [];
      while (
        lines[i]?.trim() &&
        !/^(#|\||- |\d+\. |> |```|~~~~)/.test(lines[i])
      )
        text.push(lines[i++]);
      out.push(`<p>${inline(text.join(" "))}</p>`);
    }
  }
  return out.join("\n");
}

const font = (p) => pathToFileURL(resolve(root, p)).href;
const style = `
body{font-family:Inter,"Segoe UI",sans-serif;font-size:10.5pt;line-height:1.5;color:#17212f;margin:0}
h1,h2,h3{font-family:Montserrat,"Segoe UI",sans-serif;color:#052651;break-after:avoid}
h1{font-size:19pt}h2{font-size:14pt;border-bottom:2px solid #f89e14;padding-bottom:3px}h3{font-size:12pt}
code,pre{font-family:Consolas,monospace;font-size:9pt;background:#f3f6fa}
pre{padding:8px;white-space:pre-wrap;overflow-wrap:anywhere}
table{border-collapse:collapse;width:100%}th,td{border:1px solid #cfd8e6;padding:4px 7px;text-align:left;vertical-align:top;overflow-wrap:anywhere}
th{background:#052651;color:#fff}tr{break-inside:avoid}
figure{margin:12px 0;break-inside:avoid;text-align:center}figure img{max-width:100%;max-height:105mm;border:1px solid #cfd8e6}
figcaption{font-size:9pt;color:#5b6675}
.cover{height:245mm;break-after:page;display:flex;flex-direction:column;justify-content:center}
.cover img{width:90mm}.cover h1{font-size:28pt;border:0}
.front{break-after:page}.toc div{display:flex;gap:6px}.toc div i{flex:1;border-bottom:1px dotted #9aa7b8;margin-bottom:5px}
.toc .l3{margin-left:8mm;font-size:9.5pt}
blockquote{margin:0;padding:6px 10px;border-left:3px solid #f89e14;background:#fff8ec}
`;

const words = {
  fr: [
    "Sommaire",
    "Historique des révisions",
    "Version",
    "Date",
    "Modification",
    "Édition de cette version",
    "Publié par",
    "Figure",
  ],
  en: [
    "Contents",
    "Revision history",
    "Version",
    "Date",
    "Change",
    "Edition of this version",
    "Published by",
    "Figure",
  ],
};

// [file name, title FR, title EN, sources(lang), figures(lang): [heading start, image, caption]]
const shot = (lang, name) => `docs/images/${lang}/${name}.png`;
const setup = (lang, name) => `docs/images/installer/${lang}/${name}.png`;
const books = [
  [
    "user-manual",
    "Manuel utilisateur",
    "User manual",
    (l) => [`docs/USER_GUIDE.${l}.md`],
    (l) => [
      [
        l === "fr" ? "Installation et premier" : "Installation and first",
        "docs/images/fr/01-first-run.png",
        l === "fr" ? "Premier lancement" : "First launch (French interface)",
      ],
      [
        l === "fr" ? "L’interface" : "The interface",
        shot(l, "03-home"),
        l === "fr" ? "Écran d’accueil" : "Home screen",
      ],
      [
        l === "fr" ? "Choisir une source" : "Choose a source",
        shot(l, "04-source"),
        l === "fr"
          ? "Source choisie et diagnostic"
          : "Chosen source and diagnosis",
      ],
      [
        l === "fr" ? "Analyser" : "Scan",
        shot(l, "13-types"),
        l === "fr"
          ? "Types recherchés par l’analyse profonde"
          : "Deep scan file types",
      ],
      [
        l === "fr" ? "Choisir et prévisualiser" : "Choose and preview",
        shot(l, "05-results"),
        l === "fr" ? "Résultats d’une analyse rapide" : "Quick scan results",
      ],
      [
        l === "fr" ? "Choisir et prévisualiser" : "Choose and preview",
        shot(l, "06-preview"),
        l === "fr" ? "Aperçu et export" : "Preview and export",
      ],
      [
        l === "fr" ? "Images disque" : "Disk images",
        shot(l, "07-manage"),
        l === "fr" ? "Gérer un support" : "Manage storage",
      ],
      [
        l === "fr" ? "Formater un support" : "Formatting a removable",
        shot(l, "14-format"),
        l === "fr" ? "Formater un support amovible" : "Format a removable drive",
      ],
      [
        l === "fr" ? "Effacement" : "Erasure",
        shot(l, "08-erase"),
        l === "fr" ? "Simulation d’effacement" : "Erasure simulation",
      ],
      [
        l === "fr" ? "Réglages</h2>" : "Settings</h2>",
        shot(l, "12-settings"),
        l === "fr" ? "Réglages" : "Settings",
      ],
      [
        l === "fr" ? "Sessions, rapports" : "Sessions, reports",
        shot(l, "09-sessions"),
        l === "fr" ? "Sessions" : "Sessions",
      ],
    ],
  ],
  [
    "windows-installation",
    "Guide d’installation Windows",
    "Windows installation guide",
    (l) => [`docs/installation/windows.${l}.md`],
    () => [],
  ],
  [
    "linux-installation",
    "Guide d’installation Linux",
    "Linux installation guide",
    (l) => [`docs/installation/linux.${l}.md`],
    () => [],
  ],
  [
    "advanced-recovery",
    "Guide de récupération avancée",
    "Advanced recovery guide",
    (l) => [`docs/user-guides/advanced-recovery.${l}.md`],
    () => [],
  ],
  [
    "security-privacy",
    "Sécurité et confidentialité",
    "Security and privacy",
    (l) => [`docs/security/security-privacy.${l}.md`],
    () => [],
  ],
  [
    "administration",
    "Guide administrateur et dépannage",
    "Administrator and troubleshooting guide",
    (l) => [`docs/technical/administration.${l}.md`],
    () => [],
  ],
  [
    "developer",
    "Guide du développeur",
    "Developer guide",
    (l) => [`docs/DEVELOPER.${l}.md`],
    () => [],
  ],
  [
    "legal",
    "Documents juridiques",
    "Legal documents",
    (l) =>
      [
        "license-agreement",
        "terms-of-use",
        "privacy",
        "disclaimer",
        "security-data",
        "copyright-trademark",
        "contributing",
      ].map((n) => `docs/legal/${n}.${l}.md`),
    () => [],
  ],
];

const browser = await chromium.launch({ channel: "chrome" });
const page = await browser.newPage();
const temp = resolve(root, "dist-release/pdf-temp.html");
mkdirSync(dirname(temp), { recursive: true });
let failed = false;
for (const lang of ["fr", "en"]) {
  const w = words[lang];
  mkdirSync(resolve(root, "docs/pdf", lang), { recursive: true });
  for (const [name, fr, en, sources, figures] of books) {
    const title = lang === "fr" ? fr : en;
    const files = sources(lang);
    let body = files
      .map((f) => {
        let text = readFileSync(resolve(root, f), "utf8");
        // Images written in the Markdown itself are resolved from its folder.
        const images = [];
        text = text.replace(
          /^!\[([^\]]*)\]\(([^)]+)\)$/gm,
          (_, caption, src) => {
            images.push([caption, resolve(root, dirname(f), src)]);
            return `@@${images.length - 1}@@`;
          },
        );
        let part = html(text).replace(/<p>@@(\d+)@@<\/p>/g, (_, i) =>
          figure(images[i][1], images[i][0]),
        );
        // The first title is on the cover already; further files start a new page.
        part =
          files.length > 1
            ? part
                .replace("<h1>", '<h2 style="break-before:page">')
                .replace("</h1>", "</h2>")
            : part.replace(/<h1>.*?<\/h1>/, "");
        return part;
      })
      .join("\n");
    for (const [heading, image, caption] of figures(lang).reverse()) {
      const at = body.indexOf(`>${heading}`);
      if (at < 0) {
        console.error(`${name}.${lang}: no heading "${heading}"`);
        failed = true;
        continue;
      }
      const end = body.indexOf("</h2>", at) + 5;
      body =
        body.slice(0, end) +
        figure(resolve(root, image), caption) +
        body.slice(end);
    }
    let number = 0;
    body = body.replace(
      /<figcaption>/g,
      () => `<figcaption>${w[7]} ${++number}. `,
    );
    const headings = [...body.matchAll(/<h([23])[^>]*>(.*?)<\/h\1>/g)].map(
      (m) => [Number(m[1]), m[2].replace(/<[^>]+>/g, "")],
    );
    const write = (numbers) =>
      writeFileSync(
        temp,
        `<!doctype html><html lang="${lang}"><meta charset="utf-8"><title>Monthe Recovery · ${title}</title><style>${style}</style>
<div class="cover"><img src="${font("logo/Monthe-Recovery-Kit/Logo-Couleur.png")}" alt=""><h1>${title}</h1><p>Monthe Recovery ${version} · ${date}</p>
<p>${w[6]} ETS MONTHE NETWORK, Yaoundé, Cameroun<br>© ING. MOMO GODI YVAN · CC BY 4.0</p></div>
<div class="front"><p><strong>${w[1]}</strong></p><table><tr><th>${w[2]}</th><th>${w[3]}</th><th>${w[4]}</th></tr><tr><td>${version}</td><td>${date}</td><td>${w[5]}</td></tr></table>
<p><strong>${w[0]}</strong></p><div class="toc">${headings.map(([level, text], i) => `<div class="l${level}"><span>${text}</span><i></i><span>${numbers[i] ?? "00"}</span></div>`).join("")}</div></div>
${body}</html>`,
      );
    const target = resolve(root, "docs/pdf", lang, `${name}.pdf`);
    const print = async () => {
      await page.goto(pathToFileURL(temp).href, { waitUntil: "load" });
      const small = (text) =>
        `<div style="font-size:8px;width:100%;padding:0 16mm;color:#5b6675">${text}</div>`;
      await page.pdf({
        path: target,
        format: "A4",
        margin: { top: "18mm", bottom: "18mm", left: "16mm", right: "16mm" },
        displayHeaderFooter: true,
        headerTemplate: small(`Monthe Recovery ${version} · ${title}`),
        footerTemplate: small(
          '<div style="text-align:right"><span class="pageNumber"></span> / <span class="totalPages"></span></div>',
        ),
        outline: true,
        tagged: true,
        printBackground: true,
      });
    };
    write([]);
    await print();
    const marks = JSON.parse(
      execFileSync("python", [resolve(root, "scripts/pdf_pages.py"), target], {
        env: { ...process.env, PYTHONUTF8: "1" },
        encoding: "utf8",
      }),
    );
    // Bookmarks come in reading order: match each heading to the next one with its text.
    const plain = (s) => s.replace(/&amp;/g, "&").replace(/\s+/g, " ").trim();
    let from = 0;
    const numbers = headings.map(([, text]) => {
      const at = marks.findIndex(
        (m, i) => i >= from && plain(m[0]) === plain(text),
      );
      if (at < 0) return "";
      from = at + 1;
      return marks[at][1];
    });
    if (numbers.includes("")) {
      console.error(`${name}.${lang}: heading without page number`);
      failed = true;
    }
    write(numbers);
    await print();
    console.log(`${lang}/${name}.pdf`);
  }
}
await browser.close();
rmSync(temp);
process.exit(failed ? 1 : 0);

function figure(path, caption) {
  return `<figure><img src="${pathToFileURL(path).href}" alt=""><figcaption>${escape(caption)}</figcaption></figure>`;
}
