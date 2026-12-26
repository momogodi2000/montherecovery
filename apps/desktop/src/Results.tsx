// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  CheckCircle2,
  CircleAlert,
  FolderOpen,
  Pause,
  RotateCcw,
  Square,
} from "lucide-react";
import {
  rpc,
  type FileRow,
  type Job,
  type Preview,
  type Receipt,
  type Source,
} from "./api";

type T = (fr: string, en: string) => string;
const PAGE = 50;
const LIMIT = 500;

/** One scan: progress, filtered results, preview, verified export and reports. */
export function Results({
  t,
  job,
  source,
  task,
  refresh,
  handle,
  notify,
  resume,
  bytes,
  states,
  modes,
  labels,
  pickers,
}: {
  t: T;
  job: Job;
  source?: Source;
  task: (fn: () => Promise<void>) => void;
  refresh: () => Promise<void>;
  handle: (e: unknown) => void;
  notify: (message: string) => void;
  resume: () => void;
  bytes: (n: number) => string;
  states: Record<string, string>;
  modes: Record<string, string>;
  labels: Record<string, string>;
  pickers: ReactNode;
}) {
  const [rows, list] = useState<FileRow[]>([]);
  // Selected ids and their sizes, so the space needed is known across pages.
  const [chosen, select] = useState(new Map<number, number>());
  const [query, search] = useState("");
  const [status, filter] = useState("");
  const [ext, type] = useState("");
  const [sort, order] = useState("");
  const [offset, turn] = useState(0);
  const [folder, open] = useState("");
  const [folders, known] = useState<string[]>([]);
  const [receipts, report] = useState<Receipt[]>([]);
  const [kinds, count] = useState<[string, number, number][]>([]);
  // Speed since this screen started watching the scan.
  const since = useRef<{ at: number; offset: number }>(undefined);
  const [preview, show] = useState<{ name: string; value: Preview }>();
  const [operator, sign] = useState("");
  const [keep, keepFolders] = useState(true);
  const running = job.state === "running" || job.state === "created";
  if (!running) since.current = undefined;
  else if (!since.current && job.offset)
    since.current = { at: Date.now(), offset: job.offset };
  const elapsed = since.current ? (Date.now() - since.current.at) / 1000 : 0;
  const speed =
    elapsed > 2 ? (job.offset - since.current!.offset) / elapsed : 0;
  const left = speed > 0 ? (job.size - job.offset) / speed : 0;
  const needed = [...chosen.values()].reduce((a, b) => a + b, 0);
  const listing = (after: number, limit: number) =>
    rpc<FileRow[]>("list_candidates", {
      job_id: job.id,
      status,
      search: query,
      ext,
      sort,
      folder,
      after,
      limit,
    });
  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      listing(offset, PAGE + 1)
        .then((data) => {
          if (live) list(data);
        })
        .catch(handle);
    }, 140);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [job.id, status, query, ext, sort, folder, offset, job.count, job.state]);
  useEffect(() => {
    rpc<[string, number, number][]>("summary", { job_id: job.id })
      .then(count)
      .catch(handle);
  }, [job.id, job.count, job.state]);
  useEffect(() => {
    if (job.mode === "quick" && !running)
      rpc<string[]>("list_folders", { job_id: job.id })
        .then(known)
        .catch(handle);
  }, [job.id, job.count, job.state]);
  const from = (set: (v: string) => void) => (value: string) => {
    set(value);
    turn(0);
  };
  const toggle = (row: FileRow, on: boolean) => {
    const next = new Map(chosen);
    if (on) next.set(row.id, row.size);
    else next.delete(row.id);
    select(next);
  };
  return (
    <section className="sheet">
      <div className="row">
        <h2>
          {modes[job.mode]}, {states[job.state].toLowerCase()}
        </h2>
        <span>
          {job.count} {t("résultat(s)", "result(s)")}
        </span>
      </div>
      {running && (
        <>
          <progress
            max={job.size}
            value={job.mode === "deep" ? job.offset : undefined}
          />
          <div className="row buttons">
            {job.mode === "deep" && (
              <span>
                {bytes(job.offset)} / {bytes(job.size)}
                {speed > 0 &&
                  `, ${bytes(Math.round(speed))}/s, ${
                    left < 90
                      ? t(
                          "moins de 2 minutes restantes",
                          "under 2 minutes left",
                        )
                      : `${Math.round(left / 60)} ${t("minutes restantes", "minutes left")}`
                  }`}
              </span>
            )}
            {["pause_job", "cancel_job"].map((cmd, i) => (
              <button
                key={cmd}
                onClick={() =>
                  task(async () => {
                    await rpc(cmd, { job_id: job.id });
                    await refresh();
                  })
                }
              >
                {i ? <Square /> : <Pause />}
                {i ? t("Annuler", "Cancel") : t("Pause", "Pause")}
              </button>
            ))}
          </div>
        </>
      )}
      {!running && job.state !== "done" && job.state !== "cancelled" && (
        <>
          <p>
            {job.state === "failed"
              ? t(
                  "Analyse interrompue par une erreur. Essayez le mode profond si le format est incompatible.",
                  "A scan error occurred. Try a deep scan if the format is unsupported.",
                )
              : t("La progression a été enregistrée.", "Progress saved.")}
          </p>
          <button onClick={resume}>
            <RotateCcw />
            {t("Reprendre", "Resume")}
          </button>
        </>
      )}
      {job.state === "failed" && job.last_event && (
        <div className="alert" role="alert">
          <CircleAlert />
          {labels[job.last_event] ?? job.last_event}
        </div>
      )}
      {kinds.length > 0 && (
        <div
          className="chips"
          role="group"
          aria-label={t("Type de fichier", "File type")}
        >
          {[["", job.count, 0] as [string, number, number], ...kinds].map(
            ([kind, files, size]) => (
              <button
                key={kind}
                aria-pressed={ext === kind}
                onClick={() => from(type)(kind)}
              >
                {kind ? kind.toUpperCase() : t("Tous les types", "All types")}
                <small>
                  {files}
                  {size > 0 && `, ${bytes(size)}`}
                </small>
              </button>
            ),
          )}
        </div>
      )}
      <div className="filters">
        <input
          type="search"
          placeholder={t("Rechercher un nom", "Search names")}
          aria-label={t("Rechercher", "Search")}
          value={query}
          onChange={(e) => from(search)(e.target.value)}
        />
        <select
          aria-label={t("État", "Status")}
          value={status}
          onChange={(e) => from(filter)(e.target.value)}
        >
          <option value="">{t("Tous les états", "All statuses")}</option>
          {["valid", "partial", "suspect", "unverifiable"].map((k) => (
            <option key={k} value={k}>
              {states[k]}
            </option>
          ))}
        </select>
        {folders.length > 0 && (
          <select
            aria-label={t("Dossier", "Folder")}
            value={folder}
            onChange={(e) => from(open)(e.target.value)}
          >
            <option value="">{t("Tous les dossiers", "All folders")}</option>
            {folders.map((path) => {
              const parts = path.split("/").slice(0, -1);
              return (
                <option key={path} value={path}>
                  {"\u00a0\u00a0".repeat(parts.length - 1)}
                  {parts[parts.length - 1]}
                </option>
              );
            })}
          </select>
        )}
        <select
          aria-label={t("Trier par", "Sort by")}
          value={sort}
          onChange={(e) => from(order)(e.target.value)}
        >
          <option value="">
            {t("Ordre de découverte", "Discovery order")}
          </option>
          <option value="name">{t("Nom", "Name")}</option>
          <option value="size">{t("Taille", "Size")}</option>
          <option value="date">{t("Date", "Date")}</option>
        </select>
      </div>
      <div className="results">
        <table>
          <thead>
            <tr>
              <th>{t("Fichier", "File")}</th>
              <th>{t("Taille", "Size")}</th>
              <th>{t("État", "Status")}</th>
              <th>{t("Pourquoi", "Reason")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.slice(0, PAGE).map((r) => (
              <tr key={r.id}>
                <td>
                  <label>
                    <input
                      type="checkbox"
                      checked={chosen.has(r.id)}
                      onChange={(e) => toggle(r, e.target.checked)}
                    />
                    {r.name}
                  </label>
                  <small className="meta">
                    {r.deleted && <span>{t("Supprimé", "Deleted")}</span>}
                    {r.modified && (
                      <span>{r.modified.slice(0, 16).replace("T", " ")}</span>
                    )}
                    <span
                      title={
                        r.offset == null
                          ? undefined
                          : `${t("Position", "Offset")} ${r.offset}`
                      }
                    >
                      {job.mode === "deep"
                        ? t("Trouvé par signature", "Found by signature")
                        : t("Trouvé par métadonnées", "Found by metadata")}
                    </span>
                    {r.copies > 1 && (
                      <span>
                        {r.copies}{" "}
                        {t("contenus identiques", "identical copies")}
                      </span>
                    )}
                    <button
                      className="plain"
                      disabled={!source}
                      aria-label={`${t("Aperçu", "Preview")} : ${r.name}`}
                      onClick={() =>
                        task(async () =>
                          show({
                            name: r.name,
                            value: await rpc<Preview>("preview", {
                              source_id: source?.id,
                              job_id: job.id,
                              id: r.id,
                            }),
                          }),
                        )
                      }
                    >
                      {t("Aperçu", "Preview")}
                    </button>
                  </small>
                </td>
                <td>{bytes(r.size)}</td>
                <td>{states[r.status]}</td>
                <td>
                  {r.reason === "structure"
                    ? t("Structure complète", "Complete structure")
                    : r.reason === "incomplete"
                      ? t("Structure incomplète", "Incomplete structure")
                      : r.deleted
                        ? t("Réutilisation possible", "Potential reuse")
                        : t("Contenu non vérifié", "Content unchecked")}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {!rows.length && !running && (
          <p className="empty">
            {t("Aucun fichier pour cette sélection.", "No matching files.")}
          </p>
        )}
      </div>
      {preview && (
        <section className="preview" aria-label={t("Aperçu", "Preview")}>
          <div className="row">
            <h3>{preview.name}</h3>
            <button onClick={() => show(undefined)}>
              {t("Fermer", "Close")}
            </button>
          </div>
          {preview.value.kind === "image" ? (
            <img
              alt={preview.name}
              src={`data:${preview.value.mime};base64,${preview.value.data}`}
            />
          ) : (
            <pre tabIndex={0}>{preview.value.data}</pre>
          )}
          {preview.value.truncated && (
            <small>{t("Aperçu tronqué.", "Preview truncated.")}</small>
          )}
        </section>
      )}
      <div className="row buttons">
        <button
          disabled={!offset}
          onClick={() => turn(Math.max(0, offset - PAGE))}
        >
          {t("Précédent", "Previous")}
        </button>
        <button
          disabled={rows.length <= PAGE}
          onClick={() => turn(offset + PAGE)}
        >
          {t("Suivant", "Next")}
        </button>
        <button
          disabled={!rows.length}
          onClick={() =>
            task(async () => {
              const all = await listing(0, LIMIT);
              select(new Map(all.map((r) => [r.id, r.size])));
              if (all.length === LIMIT)
                notify(
                  t(
                    "Sélection limitée aux 500 premiers résultats.",
                    "Selection limited to the first 500 results.",
                  ),
                );
            })
          }
        >
          {t("Tout sélectionner", "Select all")}
        </button>
        <button disabled={!chosen.size} onClick={() => select(new Map())}>
          {t("Aucun", "None")}
        </button>
        <span role="status">
          {chosen.size} {t("sélectionné(s)", "selected")} · {bytes(needed)}
        </span>
      </div>
      {job.state === "done" && (
        <>
          {!source && pickers}
          <p>
            {t(
              "Exportez sur un autre disque. Une copie vérifiée peut rester partielle ou suspecte.",
              "Export to a different drive. A verified copy may still be partial or suspect.",
            )}{" "}
            {chosen.size > 0 &&
              `${t("Espace nécessaire :", "Space needed:")} ${bytes(needed)}.`}
          </p>
          <label>
            <input
              type="checkbox"
              checked={keep}
              onChange={(e) => keepFolders(e.target.checked)}
            />
            {t("Conserver l’arborescence", "Keep the folder structure")}
          </label>
          <div className="row buttons">
            <button
              className="primary"
              disabled={!source || !chosen.size || chosen.size > LIMIT}
              onClick={() =>
                task(async () => {
                  const data = await rpc<{
                    receipts: Receipt[];
                    requested: number;
                    manifest: boolean;
                  } | null>("export_selection", {
                    source_id: source?.id,
                    job_id: job.id,
                    ids: [...chosen.keys()],
                    keep_folders: keep,
                  });
                  if (data) {
                    report(data.receipts);
                    const ok = data.receipts.filter((r) => !r.error);
                    notify(
                      `${ok.length} / ${data.requested} ` +
                        t(
                          "fichier(s) exporté(s) avec copie vérifiée.",
                          "file(s) exported with a verified copy.",
                        ) +
                        (data.manifest ? " SHA256SUMS ✓" : ""),
                    );
                  }
                })
              }
            >
              <FolderOpen />
              {t("Choisir la destination", "Choose destination")}
            </button>
          </div>
        </>
      )}
      {!running && (
        <div className="row buttons">
          <label>
            {t("Opérateur du rapport", "Report operator")}{" "}
            <input
              value={operator}
              maxLength={120}
              onChange={(e) => sign(e.target.value)}
            />
          </label>
          {["json", "csv", "pdf"].map((format) => (
            <button
              key={format}
              disabled={!operator.trim()}
              onClick={() =>
                task(async () => {
                  const saved = await rpc("report", {
                    job_id: job.id,
                    format,
                    operator,
                  });
                  if (saved) notify(t("Rapport enregistré.", "Report saved."));
                })
              }
            >
              {t("Rapport", "Report")} {format.toUpperCase()}
            </button>
          ))}
        </div>
      )}
      {receipts.map((r, i) => (
        <div key={i} className={r.error ? "alert" : "note"}>
          {r.error ? <CircleAlert /> : <CheckCircle2 />}
          {r.name} · {r.error || r.sha256}
        </div>
      ))}
    </section>
  );
}
