// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef, useState } from "react";
import type { Settings } from "./api";
import { Documents } from "./Documents";

export const ONBOARDING = 1;
type T = (fr: string, en: string) => string;

/** First-run guide. It only reads and writes preferences, never any storage. */
export function Onboarding({
  t,
  en,
  language,
  settings,
  change,
  finish,
}: {
  t: T;
  en: boolean;
  language: (en: boolean) => void;
  settings: Settings;
  change: (s: Settings) => void;
  finish: () => void;
}) {
  const [step, go] = useState(0);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), [step]);
  const steps = [
    [
      t("Bienvenue dans Monthe Recovery", "Welcome to Monthe Recovery"),
      t(
        "Ce court guide présente l’application et ses précautions.",
        "This short guide presents the application and its precautions.",
      ),
    ],
    [
      t("Présentation", "Introduction"),
      t(
        "Monthe Recovery retrouve des fichiers, diagnostique un support et crée des images disque, entièrement hors ligne et sans compte.",
        "Monthe Recovery finds files, diagnoses drives and creates disk images, fully offline and without an account.",
      ),
    ],
    [
      t("Ce que vous pouvez faire", "What you can do"),
      t(
        "Récupérer des fichiers, parcourir un volume, créer une image, migrer des données et simuler un effacement.",
        "Recover files, browse a volume, create an image, migrate data and simulate an erasure.",
      ),
    ],
    [
      t("Protégez vos données", "Protect your data"),
      t(
        "N’écrivez plus sur le support à récupérer. Exportez vers un autre disque physique. Un fichier récupéré peut être malveillant. Le formatage et l’effacement réels sont désactivés.",
        "Stop writing to the media you want to recover. Export to another physical disk. A recovered file may be malicious. Real formatting and erasure are disabled.",
      ),
    ],
    [
      t("Autorisations", "Permissions"),
      t(
        "L’application fonctionne avec un compte standard. Lire un disque physique peut demander une autorisation du système (UAC ou polkit), accordée au seul assistant de lecture. Les images RAW n’en demandent pas.",
        "The application runs with a standard account. Reading a physical disk may ask for system permission (UAC or polkit), granted only to the read assistant. RAW images need none.",
      ),
    ],
    [
      t("Limites de la récupération", "Recovery limits"),
      t(
        "Des données écrasées ou effacées par TRIM sont perdues. Un résultat « partiel » ou « suspect » doit être vérifié. Un disque qui claque ou disparaît doit être confié à un spécialiste.",
        "Data that was overwritten or trimmed is gone. A partial or suspect result must be checked. A drive that clicks or disappears belongs with a specialist.",
      ),
    ],
    [
      t("Manuel", "Manual"),
      t(
        "Le guide reste disponible hors ligne dans « À propos ».",
        "The guide stays available offline under About.",
      ),
    ],
    [t("Configuration initiale", "Initial settings"), ""],
    [t("Confidentialité", "Privacy"), ""],
    [
      t("Vous êtes prêt", "You are ready"),
      t(
        "Aucune opération sur un support ne démarre sans votre action.",
        "No operation on any media starts without your action.",
      ),
    ],
  ];
  const [title, text] = steps[step];
  return (
    <main className="onboarding">
      <p>
        {t("Étape", "Step")} {step + 1} / {steps.length}
      </p>
      <h1 ref={heading} tabIndex={-1}>
        {title}
      </h1>
      {text && <p>{text}</p>}
      {step === 6 && <Documents t={t} en={en} />}
      {step === 7 && (
        <>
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
          <label>
            {t("Ressources des analyses", "Scan resource use")}
            <select
              value={settings.resource_mode}
              onChange={(e) =>
                change({
                  ...settings,
                  resource_mode: e.target.value as Settings["resource_mode"],
                })
              }
            >
              <option value="eco">{t("Éco", "Eco")}</option>
              <option value="normal">Normal</option>
              <option value="fast">{t("Rapide", "Fast")}</option>
            </select>
          </label>
        </>
      )}
      {step === 8 && (
        <>
          <p>
            {t(
              "Aucune télémétrie. Le réseau ne sert que si vous le demandez : mises à jour, don, assistance. L’historique et les journaux restent sur cet ordinateur.",
              "No telemetry. The network is only used when you ask for it: updates, donation, support. History and logs stay on this computer.",
            )}
          </p>
          <label>
            <input
              type="checkbox"
              checked={settings.masquer_chemins}
              onChange={(e) =>
                change({ ...settings, masquer_chemins: e.target.checked })
              }
            />
            {t("Masquer les chemins", "Mask paths")}
          </label>
          <label>
            {t("Conserver les journaux (jours)", "Keep logs (days)")}
            <input
              type="number"
              min={0}
              max={3650}
              value={settings.conserver_journaux_jours}
              onChange={(e) =>
                change({
                  ...settings,
                  conserver_journaux_jours: Number(e.target.value),
                })
              }
            />
          </label>
        </>
      )}
      <div className="row buttons">
        <button disabled={step === 0} onClick={() => go(step - 1)}>
          {t("Précédent", "Back")}
        </button>
        <button
          className="primary"
          onClick={() => (step === steps.length - 1 ? finish() : go(step + 1))}
        >
          {step === steps.length - 1
            ? t("Ouvrir l’application", "Open the application")
            : t("Suivant", "Next")}
        </button>
      </div>
    </main>
  );
}
