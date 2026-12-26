// SPDX-License-Identifier: GPL-3.0-or-later
import { ShieldCheck, CircleAlert } from "lucide-react";
import type { Diagnosis } from "./api";
import { formatBytes, type T } from "./i18n";

/** D3 mock-up 2: the main advice comes before the technical details. */
export function DiagnosisPanel({
  value,
  t,
  en,
}: {
  value: Diagnosis;
  t: T;
  en: boolean;
}) {
  const states: Record<string, string> = {
    readable: t("Lisible", "Readable"),
    incompatible: t("Incompatible", "Incompatible"),
    corrupted: t("Corrompu", "Corrupted"),
    encrypted: t("Chiffré", "Encrypted"),
    failing: t("Défaillant", "Failing"),
    unknown: t("Non détecté", "Not detected"),
  };
  const tables: Record<string, string> = {
    gpt: "GPT",
    gpt_backup: t("GPT (copie de secours)", "GPT (backup copy)"),
    lost: t(
      "Aucune table lisible : volumes retrouvés par recherche",
      "No readable table: volumes found by searching",
    ),
    mbr: "MBR",
    none: t("Aucune", "None"),
  };
  const linux = value.volumes.some((v) => v.format === "Ext4");
  return (
    <>
      <div className={value.state === "readable" ? "note" : "alert"}>
        {value.state === "readable" ? <ShieldCheck /> : <CircleAlert />}
        <span>
          {en ? value.advice_en : value.advice_fr}
          {linux &&
            " " +
              t(
                "Un volume Linux EXT4 a été détecté.",
                "A Linux EXT4 volume was detected.",
              )}
        </span>
      </div>
      <dl>
        <dt>{t("État", "State")}</dt>
        <dd>{states[value.state]}</dd>
        <dt>{t("Table de partitions", "Partition table")}</dt>
        <dd>{tables[value.table]}</dd>
        {value.volumes.map((v, i) => (
          <div key={v.start}>
            <dt>
              {t("Volume", "Volume")} {i + 1}
            </dt>
            <dd>
              {v.format}, {formatBytes(v.bytes, en)}, {states[v.state]}
              {v.state === "readable" &&
                ` (${v.files}${v.truncated ? "+" : ""} ${t("fichiers", "files")})`}
              {v.detail && <code> {v.detail}</code>}
            </dd>
          </div>
        ))}
      </dl>
    </>
  );
}
