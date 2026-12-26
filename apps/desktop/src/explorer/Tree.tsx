// SPDX-License-Identifier: GPL-3.0-or-later
import { Folder, Trash2 } from "lucide-react";
import type { Filters, T } from "./types";

/** Left pane: where the files were and what kind they are. */
export function Tree({
  t,
  filters,
  change,
  folders,
  kinds,
  total,
  bytes,
}: {
  t: T;
  filters: Filters;
  change: (part: Partial<Filters>) => void;
  folders: string[];
  kinds: [string, number, number][];
  total: number;
  bytes: (n: number) => string;
}) {
  return (
    <div role="group" className="tree" aria-label={t("Filtres", "Filters")}>
      <h3>{t("Types", "Types")}</h3>
      <ul>
        {[["", total, 0] as [string, number, number], ...kinds].map(
          ([kind, files, size]) => (
            <li key={kind}>
              <button
                aria-pressed={filters.ext === kind}
                onClick={() => change({ ext: kind })}
              >
                <span>
                  {kind ? kind.toUpperCase() : t("Tous les types", "All types")}
                </span>
                <small>
                  {files}
                  {size > 0 && `, ${bytes(size)}`}
                </small>
              </button>
            </li>
          ),
        )}
      </ul>
      <button
        className="only"
        aria-pressed={filters.deleted}
        onClick={() => change({ deleted: !filters.deleted })}
      >
        <Trash2 />
        {t("Supprimés seulement", "Deleted only")}
      </button>
      {folders.length > 0 && (
        <>
          <h3>{t("Dossiers", "Folders")}</h3>
          <ul>
            {["", ...folders].map((path) => {
              const parts = path.split("/").slice(0, -1);
              return (
                <li key={path}>
                  <button
                    aria-pressed={filters.folder === path}
                    style={{
                      paddingLeft: `${0.5 + Math.max(parts.length - 1, 0) * 0.9}rem`,
                    }}
                    onClick={() => change({ folder: path })}
                  >
                    <Folder />
                    <span>
                      {path
                        ? parts[parts.length - 1]
                        : t("Tous les dossiers", "All folders")}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </>
      )}
    </div>
  );
}
