// SPDX-License-Identifier: GPL-3.0-or-later
import { useState } from "react";
import type { Source } from "./api";
import { formatBytes, type T } from "./i18n";

export function Format({
  source,
  t,
  en,
}: {
  source: Source;
  t: T;
  en: boolean;
}) {
  const [label, setLabel] = useState("");
  const [format, setFormat] = useState("FAT32");
  const [phrase, setPhrase] = useState("");
  const valid = /^[A-Z0-9][A-Z0-9_-]{0,10}$/.test(label);
  const expected = "FORMATER " + label;
  return (
    <details className="sheet">
      <summary>
        {t("Formatage logique · désactivé", "Logical formatting · disabled")}
      </summary>
      <div className="alert">
        {t(
          "Le formatage détruit l’accès aux fichiers. Il ne constitue pas un effacement sécurisé. Les écritures sont désactivées dans cette version en attente de validation indépendante.",
          "Formatting destroys access to files. It is not secure erasure. Writes are disabled in this build pending independent review.",
        )}
      </div>
      <dl>
        <dt>{t("Support sélectionné", "Selected medium")}</dt>
        <dd>
          {source.name} · {formatBytes(source.size, en)}
        </dd>
        <dt>{t("Système de fichiers actuel", "Current filesystem")}</dt>
        <dd>{source.format}</dd>
      </dl>
      <label>
        {t("Système de fichiers envisagé", "Proposed filesystem")}
        <select
          value={format}
          onChange={(e) => {
            setFormat(e.target.value);
            setPhrase("");
          }}
        >
          <option>FAT32</option>
          <option>exFAT</option>
          <option value="NTFS">NTFS (Windows)</option>
          <option value="ext4">ext4 (Linux)</option>
        </select>
      </label>
      <label>
        {t(
          "Nom du volume · 1 à 11 caractères",
          "Volume label · 1 to 11 characters",
        )}
        <input
          maxLength={11}
          value={label}
          onChange={(e) => {
            setLabel(e.target.value.toUpperCase());
            setPhrase("");
          }}
        />
      </label>
      {label && !valid && (
        <p>
          {t(
            "Commencez par une lettre ou un chiffre. Utilisez A–Z, 0–9, _ ou -.",
            "Start with a letter or digit. Use A–Z, 0–9, _ or -.",
          )}
        </p>
      )}
      {valid && (
        <label>
          {t("Phrase de simulation", "Simulation phrase")} <b>{expected}</b>
          <input value={phrase} onChange={(e) => setPhrase(e.target.value)} />
        </label>
      )}
      {valid && phrase === expected && (
        <p role="status">
          {t(
            "Simulation uniquement. Aucun octet écrit.",
            "Simulation only. No bytes written.",
          )}
        </p>
      )}
      <button disabled>{t("Formater · désactivé", "Format · disabled")}</button>
    </details>
  );
}
