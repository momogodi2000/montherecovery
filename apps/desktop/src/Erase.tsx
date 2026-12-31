// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState } from "react";
import { CircleAlert } from "lucide-react";
import { rpc, type ErasePlan, type Source } from "./api";
import { formatBytes, type T } from "./i18n";

/** D3 mock-up 4. Simulation only: the interface has no command able to write. */
export function Erase({
  source,
  t,
  en,
  format,
}: {
  source: Source;
  t: T;
  en: boolean;
  format: () => void;
}) {
  const [plan, setPlan] = useState<ErasePlan>();
  const [phrase, type] = useState("");
  const [done, finish] = useState(false);
  const [error, fail] = useState("");
  useEffect(() => {
    setPlan(undefined);
    type("");
    finish(false);
    rpc<ErasePlan>("request_erase_plan", { source_id: source.id })
      .then(setPlan)
      .catch((e) => fail(e.message));
  }, [source.id]);
  const reasons: Record<string, string> = {
    SYSTEM_DISK: t("Disque système.", "System disk."),
    VOLUME_MOUNTED: t("Un volume est monté.", "A volume is mounted."),
    DISK_IN_USE: t("Support utilisé par une tâche.", "Used by a task."),
    READ_ONLY: t("Support en lecture seule.", "Read-only medium."),
    IDENTITY_AMBIGUOUS: t(
      "Deux supports identiques : débranchez l’un d’eux.",
      "Two identical drives: unplug one.",
    ),
    INVALID_GEOMETRY: t("Géométrie invalide.", "Invalid geometry."),
    UNIDENTIFIED_DISK: t("Support non identifié.", "Unidentified drive."),
  };
  if (error) return <div className="alert">{error}</div>;
  if (!plan) return null;
  return (
    <>
      <div className="alert">
        <CircleAlert />
        {t(
          "Une opération réelle serait définitive. Elle est désactivée tant qu’une revue indépendante n’a pas validé les protections.",
          "A real operation would be irreversible. It stays disabled until an independent review validates the safeguards.",
        )}
      </div>
      <dl>
        <dt>{t("Modèle", "Model")}</dt>
        <dd>
          {plan.identity.model}, {formatBytes(plan.identity.size, en)}
        </dd>
        <dt>{t("Numéro de série", "Serial number")}</dt>
        <dd>{plan.identity.serial ?? "—"}</dd>
        <dt>{t("Méthode", "Method")}</dt>
        <dd lang="fr">{plan.method}</dd>
        <dt>{t("Limites", "Limits")}</dt>
        <dd>
          <ul lang="fr">
            {plan.limits.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
        </dd>
      </dl>
      {source.disk && (
        <div className="note">
          <p>
            {t(
              "Cette page est une simulation : elle n’efface rien et ne fait pas de formatage bas niveau. Pour remettre à neuf le système de fichiers d’une clé USB ou d’une carte SD, utilisez le formatage (les fichiers sont perdus).",
              "This page is a simulation: it erases nothing and does no low-level format. To give a USB key or SD card a new file system, use formatting (its files are lost).",
            )}
          </p>
          <button onClick={format}>
            {t("Formater un support amovible", "Format a removable drive")}
          </button>
        </div>
      )}
      {plan.refusals.length > 0 ? (
        <div className="alert" role="alert">
          <CircleAlert />
          <span>
            {t("Cible refusée.", "Target refused.")}{" "}
            {plan.refusals.map((r) => reasons[r] ?? r).join(" ")}
          </span>
        </div>
      ) : (
        <>
          <label>
            {t("Phrase de simulation", "Simulation phrase")}{" "}
            <b>{plan.phrase}</b>
            <input
              value={phrase}
              onChange={(e) => {
                type(e.target.value);
                finish(false);
              }}
            />
          </label>
          <button
            disabled={phrase !== plan.phrase}
            onClick={() => {
              finish(true);
              type("");
            }}
          >
            {t("Simuler la confirmation", "Simulate confirmation")}
          </button>
          {done && (
            <div className="note" role="status">
              {t(
                "Phrase reconnue. Simulation terminée, aucun octet effacé.",
                "Phrase matched. Simulation ended, no bytes erased.",
              )}
            </div>
          )}
        </>
      )}
    </>
  );
}
