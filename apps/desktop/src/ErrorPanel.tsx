// SPDX-License-Identifier: GPL-3.0-or-later
import { CircleAlert } from "lucide-react";
import type { ApiError } from "./api";

type T = (fr: string, en: string) => string;

function operation(cmd: string | undefined, t: T) {
  switch (cmd) {
    case "probe":
    case "unlock":
      return t("Ouvrir un support", "Opening a drive");
    case "pick_image":
      return t("Ouvrir une image", "Opening an image");
    case "start_scan":
    case "resume_job":
      return t("Analyser", "Scanning");
    case "export_selection":
    case "verify_export":
      return t("Exporter et vérifier", "Exporting and verifying");
    case "format_drive":
      return t("Formater un support", "Formatting a drive");
    case "smart":
      return t("Lire la santé", "Reading drive health");
    case "list_devices":
      return t("Lire la liste des supports", "Reading the drive list");
    case "image":
      return t("Créer une image", "Creating an image");
    case "preview":
      return t("Afficher un aperçu", "Showing a preview");
    default:
      return undefined;
  }
}

/** What failed, why, what is needed and what to do now. */
export function ErrorPanel({
  error,
  fallback,
  retry,
  t,
  en,
}: {
  error: ApiError;
  fallback?: string;
  retry?: () => void;
  t: T;
  en: boolean;
}) {
  const help = (key: string) => error.help?.[`${key}_${en ? "en" : "fr"}`];
  const doing = operation(error.cmd, t);
  const native = error.help?.native;
  return (
    <div className="alert problem" role="alert">
      <CircleAlert />
      <div>
        <p>
          <b>
            {help("message") ??
              fallback ??
              t("Opération impossible.", "Operation failed.")}
          </b>{" "}
          {help("action")}
        </p>
        {(doing || help("access")) && (
          <dl>
            {doing && (
              <div>
                <dt>{t("Opération", "Operation")}</dt>
                <dd>{doing}</dd>
              </div>
            )}
            {help("access") && (
              <div>
                <dt>{t("Accès nécessaire", "Access needed")}</dt>
                <dd>{help("access")}</dd>
              </div>
            )}
          </dl>
        )}
        {retry && (
          <button onClick={retry}>{t("Réessayer", "Try again")}</button>
        )}
        <details>
          <summary>{t("Détail technique", "Technical detail")}</summary>
          <code>
            {error.code}
            {native != null &&
              `, ${t("code système", "system code")} ${native}`}
          </code>
        </details>
      </div>
    </div>
  );
}
