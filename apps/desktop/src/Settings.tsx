// SPDX-License-Identifier: GPL-3.0-or-later
import { rpc, type Settings } from "./api";

type T = (fr: string, en: string) => string;
export type Theme = "system" | "light" | "dark";

/** Appearance, language, resource use and privacy. */
export function SettingsPage({
  t,
  en,
  language,
  theme,
  paint,
  settings,
  configure,
  task,
  notify,
}: {
  t: T;
  en: boolean;
  language: (en: boolean) => void;
  theme: Theme;
  paint: (theme: Theme) => void;
  settings?: Settings;
  configure: (value: Settings) => void;
  task: (fn: () => Promise<void>) => void;
  notify: (message: string) => void;
}) {
  return (
    <>
      <section className="sheet">
        <h2>{t("Affichage", "Display")}</h2>
        <label>
          {t("Thème", "Theme")}
          <select
            value={theme}
            onChange={(e) => paint(e.target.value as Theme)}
          >
            <option value="system">
              {t("Comme le système", "Same as the system")}
            </option>
            <option value="light">{t("Clair", "Light")}</option>
            <option value="dark">{t("Sombre", "Dark")}</option>
          </select>
        </label>
        <label>
          {t("Langue", "Language")}
          <select
            value={en ? "en" : "fr"}
            onChange={(e) => language(e.target.value === "en")}
          >
            <option value="fr">Français</option>
            <option value="en">English</option>
          </select>
        </label>
      </section>
      {settings && (
        <section className="sheet">
          <h2>{t("Analyses et vie privée", "Scans and privacy")}</h2>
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
                {t("Éco, priorité réduite", "Eco, lower priority")}
              </option>
              <option value="normal">Normal</option>
              <option value="fast">
                {t("Rapide, aperçus plus grands", "Fast, larger previews")}
              </option>
            </select>
          </label>
          <label>
            <input
              type="checkbox"
              checked={settings.masquer_chemins}
              onChange={(e) =>
                configure({ ...settings, masquer_chemins: e.target.checked })
              }
            />
            {t(
              "Masquer les chemins dans les journaux et rapports",
              "Mask paths in logs and reports",
            )}
          </label>
          <label>
            <input
              type="checkbox"
              checked={settings.eviter_veille ?? true}
              onChange={(e) =>
                configure({ ...settings, eviter_veille: e.target.checked })
              }
            />
            {t(
              "Empêcher la mise en veille pendant les analyses, images et exports",
              "Keep the computer awake during scans, images and exports",
            )}
          </label>
          <label>
            {t("Conserver les journaux (jours)", "Keep logs (days)")}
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
            className="primary"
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
