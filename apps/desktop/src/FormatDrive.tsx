// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState } from "react";
import { rpc, type Disk, type FormatOption } from "./api";
import { driveName } from "./Drives";
import type { T } from "./explorer/types";

const NAMES: Record<string, string> = {
  exfat: "exFAT",
  fat32: "FAT32",
  ntfs: "NTFS",
  ext4: "ext4",
};

/** Real formatting of a removable medium: see it, type the phrase, confirm again. */
export function FormatDrive({
  disks,
  t,
  en,
  bytes,
  busy,
  task,
  notify,
  reload,
}: {
  disks?: Disk[];
  t: T;
  en: boolean;
  bytes: (n: number) => string;
  busy: boolean;
  task: (fn: () => Promise<void>) => void;
  notify: (message: string) => void;
  reload: () => void;
}) {
  const [options, list] = useState<FormatOption[]>([]);
  const [disk, choose] = useState("");
  const [filesystem, pick] = useState("exfat");
  const [label, setLabel] = useState("");
  const [phrase, setPhrase] = useState("");
  const [confirming, confirm] = useState(false);
  // The list follows the drives: a plug or an unplug starts the form again.
  useEffect(() => {
    rpc<FormatOption[]>("format_options")
      .then(list)
      .catch(() => list([]));
    setPhrase("");
    confirm(false);
  }, [disks]);
  const option = options.find((o) => o.disk === disk);
  const drive = disks?.find((d) => d.id === disk);
  const valid = /^[A-Z0-9][A-Z0-9_-]{0,10}$/.test(label);
  const expected = "FORMATER " + label;
  const reset = () => {
    setPhrase("");
    confirm(false);
  };
  return (
    <details className="sheet format">
      <summary>
        {t("Formater un support amovible", "Format a removable drive")}
      </summary>
      <p className="alert">
        {t(
          "Le formatage fait perdre tous les fichiers du support. Il ne les efface pas de façon sûre. Cette fonction n’a pas encore été validée sur du matériel réel.",
          "Formatting loses every file on the drive. It does not erase them securely. This function has not yet been validated on real hardware.",
        )}
      </p>
      {!options.length ? (
        <p className="empty">
          {t(
            "Aucun support amovible détecté. Les disques internes ne sont jamais proposés.",
            "No removable drive found. Internal disks are never offered.",
          )}
        </p>
      ) : (
        <label>
          {t("Support à formater", "Drive to format")}
          <select
            value={disk}
            onChange={(e) => {
              choose(e.target.value);
              reset();
            }}
          >
            <option value="">{t("Choisir…", "Choose…")}</option>
            {options.map((o) => {
              const d = disks?.find((x) => x.id === o.disk);
              return (
                <option key={o.disk} value={o.disk}>
                  {d ? driveName(d, t) : o.model}, {bytes(o.bytes)}
                </option>
              );
            })}
          </select>
        </label>
      )}
      {option?.refusal && (
        <p role="status" className="note">
          {option.help?.[en ? "message_en" : "message_fr"]}{" "}
          {option.help?.[en ? "action_en" : "action_fr"]}
        </p>
      )}
      {option && drive && !option.refusal && (
        <>
          <ul className="contents">
            {drive.volumes.map((v) => (
              <li key={v.partition}>
                {v.mounts.join(", ") || t("Sans lettre", "No letter")} {v.label}
                {": "}
                {v.fs
                  ? v.free == null
                    ? v.fs
                    : `${v.fs}, ${bytes(v.size - v.free)} ${t("de fichiers qui seront perdus", "of files that will be lost")}`
                  : t(
                      "format non reconnu. Si des fichiers comptent, récupérez-les avant de formater.",
                      "format not recognised. If files matter, recover them before formatting.",
                    )}
              </li>
            ))}
          </ul>
          <label>
            {t("Système de fichiers", "File system")}
            <select
              value={filesystem}
              onChange={(e) => {
                pick(e.target.value);
                reset();
              }}
            >
              {option.filesystems.map((f) => (
                <option key={f} value={f}>
                  {NAMES[f]}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("Nom du volume", "Volume label")}
            <input
              maxLength={11}
              value={label}
              onChange={(e) => {
                setLabel(e.target.value.toUpperCase());
                reset();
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
              {t("Recopiez la phrase", "Type the phrase")} <b>{expected}</b>
              <input
                value={phrase}
                onChange={(e) => {
                  setPhrase(e.target.value);
                  confirm(false);
                }}
              />
            </label>
          )}
          {!confirming ? (
            <button
              className="danger"
              disabled={busy || !valid || phrase !== expected}
              onClick={() => confirm(true)}
            >
              {t("Formater…", "Format…")}
            </button>
          ) : (
            <div className="alert" role="alertdialog" aria-label={expected}>
              <p>
                <b>
                  {t("Dernière confirmation.", "Last confirmation.")}{" "}
                  {driveName(drive, t)}, {bytes(drive.bytes)},{" "}
                  {NAMES[filesystem]}.
                </b>{" "}
                {t(
                  "Ses fichiers seront perdus. Ne débranchez pas pendant l’opération.",
                  "Its files will be lost. Do not unplug during the operation.",
                )}
              </p>
              <div className="row buttons">
                <button
                  className="danger"
                  disabled={busy}
                  onClick={() => {
                    confirm(false);
                    task(async () => {
                      // A refusal or failure leaves the form ready for a new attempt.
                      setPhrase("");
                      await rpc("format_drive", {
                        disk,
                        filesystem,
                        label,
                        phrase,
                        expect: {
                          model: option.model,
                          serial: option.serial,
                          bytes: option.bytes,
                        },
                      });
                      setPhrase("");
                      notify(t("Support formaté.", "Drive formatted."));
                      reload();
                    });
                  }}
                >
                  {t("Oui, formater ce support", "Yes, format this drive")}
                </button>
                <button onClick={reset}>{t("Annuler", "Cancel")}</button>
              </div>
            </div>
          )}
        </>
      )}
    </details>
  );
}
