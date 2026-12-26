// SPDX-License-Identifier: GPL-3.0-or-later
import { useState } from "react";
import {
  rpc,
  type MigrationPlan,
  type MigrationState,
  type Source,
} from "./api";
import { formatBytes, type T } from "./i18n";

/** UC5: inventory, check, copy, compare, authorise, reformat, restore, verify. */
export function Migration({
  source,
  t,
  en,
  task,
}: {
  source: Source;
  t: T;
  en: boolean;
  task: (fn: () => Promise<void>) => void;
}) {
  const [target, setTarget] = useState("exfat");
  const [renames, accept] = useState(false);
  const [plan, setPlan] = useState<MigrationPlan>();
  const [state, setState] = useState<MigrationState>();
  const [phrase, type] = useState("");
  const kinds: Record<string, string> = {
    too_large: t("Fichier trop grand", "File too large"),
    forbidden_name: t("Nom interdit", "Forbidden name"),
    collision: t("Collision de noms", "Name collision"),
    no_space: t("Espace insuffisant", "Not enough space"),
  };
  const stages = [
    ["inventoried", t("Inventorié", "Inventoried")],
    ["copied", t("Copié", "Copied")],
    ["compared", t("Comparé", "Compared")],
    ["authorized", t("Autorisé", "Authorised")],
    ["reformatted", t("Reformaté", "Reformatted")],
    ["restored", t("Restauré", "Restored")],
    ["verified", t("Vérifié", "Verified")],
  ];
  const at = stages.findIndex(([k]) => k === state?.stage);
  const step = (name: string) =>
    task(async () => {
      setState(
        await rpc<MigrationState>("migration_step", { step: name, phrase }),
      );
      type("");
    });
  return (
    <>
      <h3>{t("Migrer le support", "Migrate the drive")}</h3>
      <p>
        {t(
          "La source est seulement lue. La sauvegarde, sur un autre disque, n’est jamais supprimée.",
          "The source is only read. The backup, on another disk, is never deleted.",
        )}
      </p>
      <ol className="stages">
        {stages.map(([key, label], i) => (
          <li key={key} aria-current={i === at ? "step" : undefined}>
            {label}
            {i <= at && " ✓"}
          </li>
        ))}
      </ol>
      {!state && (
        <div className="row buttons">
          <label>
            {t("Format visé", "Target format")}{" "}
            <select
              value={target}
              onChange={(e) => {
                setTarget(e.target.value);
                setPlan(undefined);
              }}
            >
              <option value="exfat">exFAT</option>
              <option value="fat32">FAT32</option>
              <option value="ntfs">NTFS</option>
              <option value="ext4">EXT4</option>
            </select>
          </label>
          <label>
            <input
              type="checkbox"
              checked={renames}
              onChange={(e) => {
                accept(e.target.checked);
                setPlan(undefined);
              }}
            />
            {t("Accepter les renommages", "Accept renames")}
          </label>
          <button
            onClick={() =>
              task(async () => {
                const value = await rpc<MigrationPlan | null>(
                  "create_migration_plan",
                  {
                    source_id: source.id,
                    target,
                    accept_renames: renames,
                  },
                );
                if (value) setPlan(value);
              })
            }
          >
            {t("Vérifier et choisir la sauvegarde", "Check and choose backup")}
          </button>
        </div>
      )}
      {plan && !state && (
        <>
          <p>
            {plan.files} {t("fichiers", "files")} ·{" "}
            {formatBytes(plan.total_bytes, en)} ·{" "}
            {formatBytes(plan.free_bytes, en)} {t("libres", "free")} ·{" "}
            {plan.problem_count} {t("problème(s)", "problem(s)")}
          </p>
          <ul>
            {plan.problems.map((p, i) => (
              <li key={i}>
                {kinds[p.kind]} {p.path}
              </li>
            ))}
          </ul>
          <button
            className="primary"
            disabled={!plan.can_start && !plan.resumable}
            onClick={() =>
              task(async () =>
                setState(await rpc<MigrationState>("run_migration")),
              )
            }
          >
            {plan.resumable
              ? t("Reprendre la copie", "Resume copy")
              : t("Copier puis comparer", "Copy then compare")}
          </button>
        </>
      )}
      {state?.stage === "compared" && (
        <>
          <label>
            {t(
              "La copie est identique. Pour autoriser le reformatage, saisissez",
              "The copy is identical. To authorise reformatting, type",
            )}{" "}
            <b>{state.phrase}</b>
            <input value={phrase} onChange={(e) => type(e.target.value)} />
          </label>
          <button
            disabled={phrase !== state.phrase}
            onClick={() => step("authorize")}
          >
            {t("Autoriser le reformatage", "Authorise reformatting")}
          </button>
        </>
      )}
      {state?.stage === "authorized" && (
        <>
          <p>
            {t(
              "Reformatez maintenant le support avec l’outil de votre système, puis désignez le volume vide.",
              "Now reformat the drive with your operating system tool, then select the empty volume.",
            )}
          </p>
          <button onClick={() => step("reformatted")}>
            {t("Désigner le volume reformaté", "Select the reformatted volume")}
          </button>
        </>
      )}
      {(state?.stage === "reformatted" || state?.stage === "restored") && (
        <button onClick={() => step("restore")}>
          {t("Restaurer et vérifier", "Restore and verify")}
        </button>
      )}
      {state?.stage === "verified" && (
        <div className="note" role="status">
          {t(
            "Restauration vérifiée. La sauvegarde est conservée.",
            "Restore verified. The backup is kept.",
          )}
        </div>
      )}
      {state && state.transformations.length > 0 && (
        <details>
          <summary>{t("Transformations", "Transformations")}</summary>
          <ul>
            {state.transformations.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
