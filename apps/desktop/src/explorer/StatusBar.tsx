// SPDX-License-Identifier: GPL-3.0-or-later
import { useState, type ReactNode } from "react";
import { CheckCircle2, CircleAlert, FolderOpen } from "lucide-react";
import { rpc, type Job, type Receipt, type Source } from "../api";
import { LIMIT, type T } from "./types";

/** Bottom: the selection, the verified export and the reports. */
export function StatusBar({
  t,
  job,
  source,
  chosen,
  all,
  none,
  task,
  notify,
  bytes,
  pickers,
}: {
  t: T;
  job: Job;
  source?: Source;
  chosen: Map<number, number>;
  all: () => void;
  none: () => void;
  task: (fn: () => Promise<void>) => void;
  notify: (message: string) => void;
  bytes: (n: number) => string;
  pickers: ReactNode;
}) {
  const [receipts, report] = useState<Receipt[]>([]);
  const [operator, sign] = useState("");
  const [keep, keepFolders] = useState(true);
  const running = job.state === "running" || job.state === "created";
  const needed = [...chosen.values()].reduce((a, b) => a + b, 0);
  return (
    <>
      <div className="row buttons">
        <button onClick={all}>{t("Tout sélectionner", "Select all")}</button>
        <button disabled={!chosen.size} onClick={none}>
          {t("Aucun", "None")}
        </button>
        <span role="status">
          {chosen.size} {t("sélectionné(s)", "selected")}, {bytes(needed)}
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
    </>
  );
}
