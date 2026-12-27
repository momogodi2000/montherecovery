// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState } from "react";
import { rpc, type FileRow, type Preview, type Source } from "../api";
import { fileName, folderOf, reasonText, type T } from "./types";

/** Right pane: what the focused file is and what it looks like. */
export function Inspector({
  t,
  row,
  jobId,
  mode,
  source,
  bytes,
  states,
  handle,
}: {
  t: T;
  row?: FileRow;
  jobId: number;
  mode: string;
  source?: Source;
  bytes: (n: number) => string;
  states: Record<string, string>;
  handle: (e: unknown) => void;
}) {
  const [preview, show] = useState<Preview>();
  const [reading, read] = useState(false);
  const [seen, observe] = useState<{
    fragments: number;
    overwritten: boolean;
  }>();
  useEffect(() => {
    let live = true;
    observe(undefined);
    if (row)
      rpc<{ fragments: number; overwritten: boolean }>("indicators", {
        job_id: jobId,
        id: row.id,
      })
        .then((value) => live && observe(value))
        .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [row?.id, jobId]);
  useEffect(() => {
    let live = true;
    show(undefined);
    if (!row || !source) return;
    read(true);
    // A short delay: arrowing through a list must not read every file.
    const timer = setTimeout(() => {
      rpc<Preview>("preview", {
        source_id: source.id,
        job_id: jobId,
        id: row.id,
      })
        .then((value) => live && show(value))
        .catch((e) => live && handle(e))
        .finally(() => live && read(false));
    }, 200);
    return () => {
      live = false;
      clearTimeout(timer);
      read(false);
    };
  }, [row?.id, source?.id, jobId]);
  if (!row)
    return (
      <aside className="inspector" aria-label={t("Détails", "Details")}>
        <p>
          {t(
            "Choisissez un fichier pour voir son contenu et ses informations.",
            "Choose a file to see its content and details.",
          )}
        </p>
      </aside>
    );
  const facts: [string, string][] = [
    [t("Taille", "Size"), bytes(row.size)],
    [t("Dossier", "Folder"), folderOf(row.name) || "—"],
    [t("Modifié", "Modified"), row.modified?.replace("T", " ") ?? "—"],
    [t("État", "Status"), states[row.status]],
    [t("Pourquoi", "Reason"), reasonText(row, t)],
    [
      t("Trouvé par", "Found by"),
      mode === "deep"
        ? t("signature", "signature")
        : t("métadonnées", "metadata"),
    ],
    [t("Position", "Offset"), row.offset == null ? "—" : String(row.offset)],
  ];
  const chances: string[] = [];
  if (seen) {
    if (seen.fragments === 0)
      chances.push(
        t(
          "Aucune position connue : le contenu ne peut pas être relu.",
          "No known position: the content cannot be read back.",
        ),
      );
    if (seen.fragments > 1)
      chances.push(
        t(
          `Fichier en ${seen.fragments} morceaux.`,
          `File in ${seen.fragments} pieces.`,
        ),
      );
    if (seen.overwritten)
      chances.push(
        t(
          "Une partie de sa place appartient maintenant à un autre fichier.",
          "Part of its space now belongs to another file.",
        ),
      );
    if (row.deleted)
      chances.push(
        t(
          "Fichier supprimé : sur un SSD, le contenu est souvent déjà effacé (TRIM).",
          "Deleted file: on an SSD the content is often already erased (TRIM).",
        ),
      );
  }
  if (chances.length)
    facts.push([t("Constaté", "Observed"), chances.join(" ")]);
  if (row.copies > 1)
    facts.push([
      t("Contenus identiques", "Identical copies"),
      String(row.copies),
    ]);
  return (
    <aside className="inspector" aria-label={t("Détails", "Details")}>
      <h3>{fileName(row.name)}</h3>
      <section className="preview" aria-label={t("Aperçu", "Preview")}>
        {!source ? (
          <p>
            {t(
              "Sélectionnez de nouveau la source pour voir l’aperçu.",
              "Select the source again to see the preview.",
            )}
          </p>
        ) : !preview ? (
          <p role="status">
            {reading
              ? t("Lecture de l’aperçu…", "Reading the preview…")
              : t("Aperçu non disponible.", "No preview available.")}
          </p>
        ) : preview.kind === "image" ? (
          <img
            alt={row.name}
            src={`data:${preview.mime};base64,${preview.data}`}
          />
        ) : (
          <pre tabIndex={0}>{preview.data}</pre>
        )}
        {preview?.truncated && (
          <small>{t("Aperçu tronqué.", "Preview truncated.")}</small>
        )}
      </section>
      <dl>
        {facts.map(([name, value]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </aside>
  );
}
