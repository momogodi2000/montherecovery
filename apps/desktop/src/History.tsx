// SPDX-License-Identifier: GPL-3.0-or-later
import { Trash2 } from "lucide-react";
import { rpc } from "./api";

type T = (fr: string, en: string) => string;

/** History actions: verify an export, export or delete the history. */
export function HistoryActions({
  t,
  empty,
  task,
  refresh,
  notify,
}: {
  t: T;
  empty: boolean;
  task: (fn: () => Promise<void>) => void;
  refresh: () => Promise<void>;
  notify: (message: string) => void;
}) {
  return (
    <>
      <div className="row buttons">
        <button
          onClick={() =>
            task(async () => {
              const r = await rpc<{
                ok: number;
                changed: string[];
                missing: string[];
                rejected: number;
              } | null>("verify_export");
              if (r)
                notify(
                  `${t("Conformes", "Matching")}: ${r.ok} · ${t("modifiés", "changed")}: ${r.changed.join(", ") || 0} · ${t("absents", "missing")}: ${r.missing.join(", ") || 0} · ${t("lignes refusées", "rejected lines")}: ${r.rejected}`,
                );
            })
          }
        >
          {t("Vérifier un export", "Verify an export")}
        </button>
        <button
          onClick={() =>
            task(async () => {
              if ((await rpc<number | null>("import_session")) !== null)
                await refresh();
            })
          }
        >
          {t("Importer une session", "Import a session")}
        </button>
        <button onClick={() => task(() => rpc("export_history"))}>
          {t("Exporter l’historique", "Export history")}
        </button>
        <button
          disabled={empty}
          onClick={() =>
            task(async () => {
              if (
                window.confirm(
                  t(
                    "Supprimer tout l’historique local ?",
                    "Delete all local history?",
                  ),
                )
              ) {
                await rpc("delete_all");
                await refresh();
              }
            })
          }
        >
          <Trash2 />
          {t("Tout supprimer", "Delete all")}
        </button>
      </div>
    </>
  );
}
