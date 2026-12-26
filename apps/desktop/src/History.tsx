// SPDX-License-Identifier: GPL-3.0-or-later
import { Trash2 } from "lucide-react";
import { rpc, type Settings } from "./api";

type T = (fr: string, en: string) => string;

/** History actions (verify, export, delete) and the application settings. */
export function HistoryActions({
  t,
  en,
  empty,
  settings,
  configure,
  task,
  refresh,
  notify,
}: {
  t: T;
  en: boolean;
  empty: boolean;
  settings?: Settings;
  configure: (value: Settings) => void;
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
      {settings && (
        <section className="sheet">
          <h2>{t("Réglages", "Settings")}</h2>
          <label>
            {t("Ressources utilisées pour les analyses", "Scan resource use")}
            <select
              value={settings.resource_mode ?? "eco"}
              onChange={(e) =>
                configure({
                  ...settings,
                  resource_mode: e.target.value as Settings["resource_mode"],
                })
              }
            >
              <option value="eco">
                {t("Éco · priorité réduite", "Eco · lower priority")}
              </option>
              <option value="normal">Normal</option>
              <option value="fast">
                {t("Rapide · aperçus plus grands", "Fast · larger previews")}
              </option>
            </select>
          </label>
          <label>
            <input
              type="checkbox"
              checked={settings.masquer_chemins}
              onChange={(e) =>
                configure({
                  ...settings,
                  masquer_chemins: e.target.checked,
                })
              }
            />
            {t(
              "Masquer les chemins dans les journaux et rapports",
              "Mask paths in logs and reports",
            )}
          </label>
          <label>
            {t("Conserver les journaux (jours)", "Keep logs (days)")}{" "}
            <input
              type="number"
              min={0}
              max={3650}
              value={settings.conserver_journaux_jours}
              onChange={(e) =>
                configure({
                  ...settings,
                  conserver_journaux_jours: Number(e.target.value),
                })
              }
            />
          </label>
          <button
            onClick={() =>
              task(async () => {
                await rpc("save_settings", {
                  settings: { ...settings, langue: en ? "en" : "fr" },
                });
                notify(
                  t(
                    "Réglages enregistrés. Ils s’appliquent aux journaux au prochain démarrage.",
                    "Settings saved. Log settings apply at next start.",
                  ),
                );
              })
            }
          >
            {t("Enregistrer", "Save")}
          </button>
        </section>
      )}
    </>
  );
}
